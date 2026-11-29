use std::{
    io::Cursor,
    time::{Duration, Instant},
};

use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits, RgbaImage,
};
use moxcms::{
    ColorProfile, DataColorSpace, Layout, RenderingIntent, TransformExecutor, TransformOptions,
};

use crate::{
    domain::{
        EncodeSettings, MAX_DIMENSION, MAX_FILE_BYTES, MAX_PIXELS, MetadataPolicy, OutputFormat,
        validate_dimensions,
    },
    error::{AppError, Result},
    metadata::{MAX_PROFILE_BYTES, Metadata},
};

pub use crate::metadata::read_profile;

#[derive(Debug)]
pub struct Encoded {
    pub bytes: Vec<u8>,
    pub thumbnail: Vec<u8>,
    pub source_format: OutputFormat,
    pub source_width: u32,
    pub source_height: u32,
    pub format: OutputFormat,
    pub width: u32,
    pub height: u32,
    pub elapsed_ms: u64,
}

fn invalid(error: impl std::fmt::Display) -> AppError {
    AppError::Invalid(format!("Could not decode or encode this image: {error}"))
}

fn detect(bytes: &[u8]) -> Result<(ImageFormat, OutputFormat)> {
    match image::guess_format(bytes) {
        Ok(ImageFormat::Jpeg) => Ok((ImageFormat::Jpeg, OutputFormat::Jpeg)),
        Ok(ImageFormat::Png) => Ok((ImageFormat::Png, OutputFormat::Png)),
        Ok(ImageFormat::WebP) => Ok((ImageFormat::WebP, OutputFormat::Webp)),
        _ => Err(AppError::Invalid(
            "Unsupported image. Choose a static JPEG, PNG or WebP file.".into(),
        )),
    }
}

fn reject_animation(bytes: &[u8], format: OutputFormat) -> Result<()> {
    let animated = match format {
        OutputFormat::Png => {
            let mut position = 8;
            let mut found = false;
            while position + 12 <= bytes.len() {
                let len =
                    u32::from_be_bytes(bytes[position..position + 4].try_into().map_err(invalid)?)
                        as usize;
                if &bytes[position + 4..position + 8] == b"acTL" {
                    found = true;
                    break;
                }
                position = match position.checked_add(len + 12) {
                    Some(p) => p,
                    None => break,
                };
            }
            found
        }
        OutputFormat::Webp => bytes.len() > 20 && &bytes[12..16] == b"VP8X" && bytes[20] & 2 != 0,
        OutputFormat::Jpeg => false,
    };
    if animated {
        return Err(AppError::Invalid(
            "Animated images are not supported. Export a static frame first.".into(),
        ));
    }
    Ok(())
}

fn convert_to_srgb<T: Copy + Default>(
    image: &mut [T],
    transform: &dyn TransformExecutor<T>,
) -> Result<()> {
    // Bound scratch space independently of the decoded image dimensions.
    let mut converted = [T::default(); 16 * 1024];
    for chunk in image.chunks_mut(converted.len()) {
        let pixels = &mut converted[..chunk.len()];
        transform.transform(chunk, pixels).map_err(invalid)?;
        chunk.copy_from_slice(pixels);
    }
    Ok(())
}

fn encode_jpeg(image: DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let rgb = if let DynamicImage::ImageRgb8(pixels) = image {
        pixels.into_raw()
    } else {
        let mut rgb = Vec::with_capacity(width * height * 3);
        let image = image.into_rgba8();
        // JPEG has no alpha channel. Composite transparent pixels over white.
        for pixel in image.pixels() {
            let alpha = u32::from(pixel[3]);
            for channel in &pixel.0[..3] {
                rgb.push(((u32::from(*channel) * alpha + 255 * (255 - alpha) + 127) / 255) as u8);
            }
        }
        rgb
    };
    let mut encoder = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
    encoder.set_size(width, height);
    encoder.set_quality(f32::from(quality));
    let mut encoder = encoder.start_compress(Vec::new()).map_err(invalid)?;
    encoder.write_scanlines(&rgb).map_err(invalid)?;
    encoder.finish().map_err(invalid)
}

fn encode_png(image: &DynamicImage) -> Result<Vec<u8>> {
    let mut encoded = Vec::new();
    image::codecs::png::PngEncoder::new(&mut encoded)
        .write_image(
            image.as_bytes(),
            image.width(),
            image.height(),
            image.color().into(),
        )
        .map_err(invalid)?;
    let mut options = oxipng::Options::from_preset(2);
    options.strip = oxipng::StripChunks::All;
    options.timeout = Some(Duration::from_secs(15));
    oxipng::optimize_from_memory(&encoded, &options).map_err(invalid)
}

fn encode_webp(image: &RgbaImage, quality: u8) -> Result<Vec<u8>> {
    Ok(
        webp::Encoder::from_rgba(image, image.width(), image.height())
            .encode_simple(false, f32::from(quality))
            .map_err(|e| invalid(format!("WebP: {e:?}")))?
            .to_vec(),
    )
}

// Enforce header and allocation limits before allocating the decoded pixel buffer.
// Source: https://docs.rs/image/latest/image/struct.Limits.html
pub fn compress(bytes: &[u8], settings: &EncodeSettings) -> Result<Encoded> {
    let started = Instant::now();
    settings.validate()?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(AppError::Invalid(
            "File exceeds the 32 MiB per-image limit.".into(),
        ));
    }
    let (image_format, source_format) = detect(bytes)?;
    reject_animation(bytes, source_format)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_PIXELS * 8 + 16 * 1024 * 1024);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), image_format);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().map_err(invalid)?;
    decoder.set_limits(limits).map_err(invalid)?;
    let (w, h) = decoder.dimensions();
    validate_dimensions(w, h)?;
    if decoder.total_bytes() > MAX_PIXELS * 8 {
        return Err(AppError::Invalid(
            "Decoded image exceeds the memory limit.".into(),
        ));
    }
    let format = settings.format.unwrap_or(source_format);
    let mut metadata = if settings.metadata == MetadataPolicy::Preserve {
        Metadata::read(bytes, source_format, format)?
    } else {
        Metadata::default()
    };
    let orientation = match metadata.take_orientation() {
        Some(orientation) => orientation,
        None => decoder.orientation().map_err(invalid)?,
    };
    let profile = decoder
        .icc_profile()
        .ok()
        .flatten()
        .filter(|profile| profile.len() <= MAX_PROFILE_BYTES);
    let rgb_profile = profile
        .as_deref()
        .and_then(|bytes| ColorProfile::new_from_slice(bytes).ok())
        .filter(|profile| profile.color_space == DataColorSpace::Rgb);
    let srgb = ColorProfile::new_srgb();
    let options = TransformOptions {
        rendering_intent: RenderingIntent::RelativeColorimetric,
        ..Default::default()
    };
    let srgb_transform = rgb_profile.as_ref().and_then(|profile| {
        profile
            .create_transform_8bit(Layout::Rgba, &srgb, Layout::Rgba, options)
            .ok()
    });
    let mut image = DynamicImage::from_decoder(decoder).map_err(invalid)?;
    image.apply_orientation(orientation);
    let (source_width, source_height) = (image.width(), image.height());
    let (width, height) = settings.dimensions(source_width, source_height)?;
    let mut thumb = image.thumbnail(160, 160).into_rgba8();
    if let Some(transform) = srgb_transform.as_deref() {
        convert_to_srgb(&mut thumb, transform)?;
    }
    let thumbnail = encode_webp(&thumb, 70)?;
    if (width, height) != (source_width, source_height) {
        image = image.resize_exact(width, height, image::imageops::FilterType::Lanczos3);
    }
    if settings.metadata != MetadataPolicy::Strip {
        metadata.profile = profile.map(Into::into);
    } else if let Some(profile) = &rgb_profile {
        // Untagged results use sRGB. Keep 16-bit samples through the transform
        // when the output format can preserve them.
        if format == OutputFormat::Png
            && matches!(
                image.color(),
                image::ColorType::L16
                    | image::ColorType::La16
                    | image::ColorType::Rgb16
                    | image::ColorType::Rgba16
            )
        {
            let transform = profile
                .create_transform_16bit(Layout::Rgba, &srgb, Layout::Rgba, options)
                .map_err(invalid)?;
            let mut pixels = image.into_rgba16();
            convert_to_srgb(&mut pixels, transform.as_ref())?;
            image = DynamicImage::ImageRgba16(pixels);
        } else if let Some(transform) = srgb_transform.as_deref() {
            let mut pixels = image.into_rgba8();
            convert_to_srgb(&mut pixels, transform)?;
            image = DynamicImage::ImageRgba8(pixels);
        }
    }
    let quality = settings.quality.unwrap_or(format.quality());
    let output = match format {
        OutputFormat::Jpeg => encode_jpeg(image, quality),
        OutputFormat::Png => encode_png(&image),
        OutputFormat::Webp => encode_webp(&image.into_rgba8(), quality),
    }?;
    let output = metadata.attach(output, format)?;
    Ok(Encoded {
        bytes: output,
        thumbnail,
        source_format,
        source_width,
        source_height,
        format,
        width,
        height,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{EncodeSettings, OutputFormat};
    use image::{ImageEncoder, Rgba, RgbaImage};
    use img_parts::{ImageICC, jpeg::Jpeg, png::Png, webp::WebP};

    fn fixture() -> Vec<u8> {
        let image =
            RgbaImage::from_fn(96, 64, |x, y| Rgba([(x * 2) as u8, (y * 3) as u8, 80, 255]));
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(&image, 96, 64, image::ExtendedColorType::Rgba8)
            .unwrap();
        bytes
    }

    #[test]
    fn jpeg_matches_rgb_pixels_composited_over_white() {
        let rgba = RgbaImage::from_fn(24, 8, |x, _| {
            Rgba([15, 75, 135, [0, 128, 255][(x / 8) as usize]])
        });
        let rgb = image::RgbImage::from_fn(24, 8, |x, _| {
            image::Rgb([[255, 255, 255], [135, 165, 195], [15, 75, 135]][(x / 8) as usize])
        });
        assert_eq!(
            encode_jpeg(DynamicImage::ImageRgb8(rgb), 85).unwrap(),
            encode_jpeg(DynamicImage::ImageRgba8(rgba), 85).unwrap(),
        );
    }

    #[test]
    fn lossless_png_preserves_16_bit_samples() {
        let samples = image::ImageBuffer::from_fn(512, 1, |x, _| image::Luma([(x * 113) as u16]));
        let source = DynamicImage::ImageLuma16(samples.clone());
        let mut png = Cursor::new(Vec::new());
        source.write_to(&mut png, ImageFormat::Png).unwrap();
        let result = compress(png.get_ref(), &EncodeSettings::default()).unwrap();
        let decoded = image::load_from_memory(&result.bytes).unwrap();
        assert_eq!(decoded.into_luma16(), samples);
    }

    #[test]
    fn stripping_a_wide_gamut_profile_keeps_16_bit_png_precision_and_alpha() {
        let pixels = image::ImageBuffer::from_fn(512, 1, |x, _| {
            image::Rgba([35000 + x as u16, 24000, 16000, 32000 + x as u16])
        });
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageRgba16(pixels.clone())
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let mut source = Png::from_bytes(png.into_inner().into()).unwrap();
        source.set_icc_profile(Some(
            ColorProfile::new_display_p3().encode().unwrap().into(),
        ));
        let source = source.encoder().bytes();

        let stripped = compress(&source, &EncodeSettings::default()).unwrap();
        assert!(read_profile(&stripped.bytes, OutputFormat::Png).is_none());
        let converted = image::load_from_memory(&stripped.bytes)
            .unwrap()
            .into_rgba16();
        let mut reds = std::collections::HashSet::new();
        for (input, output) in pixels.pixels().zip(converted.pixels()) {
            assert_eq!(input[3], output[3]);
            assert!(output[0] > input[0]);
            reds.insert(output[0]);
        }
        assert!(reds.len() > 256);
        let kept = compress(
            &source,
            &EncodeSettings {
                metadata: MetadataPolicy::Preserve,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            image::load_from_memory(&kept.bytes).unwrap().into_rgba16(),
            pixels
        );
        assert!(read_profile(&kept.bytes, OutputFormat::Png).is_some());
    }

    #[test]
    fn all_three_native_codecs_produce_decodable_images() {
        let input = fixture();
        for format in [OutputFormat::Jpeg, OutputFormat::Png, OutputFormat::Webp] {
            let result = compress(
                &input,
                &EncodeSettings {
                    format: Some(format),
                    width: Some(48),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(image::load_from_memory(&result.bytes).unwrap().width(), 48);
            assert_eq!((result.width, result.height), (48, 32));
            assert!(!result.thumbnail.is_empty());
        }
    }

    #[test]
    fn invalid_sources_fail_clearly_without_a_filename_hint() {
        assert!(
            compress(b"<svg></svg>", &Default::default())
                .unwrap_err()
                .to_string()
                .contains("JPEG")
        );
        let mut truncated = fixture();
        truncated.truncate(40);
        assert!(compress(&truncated, &Default::default()).is_err());
    }

    #[test]
    fn quality_changes_real_output_bytes() {
        let input = fixture();
        let low = compress(
            &input,
            &EncodeSettings {
                format: Some(OutputFormat::Jpeg),
                quality: Some(10),
                ..Default::default()
            },
        )
        .unwrap();
        let high = compress(
            &input,
            &EncodeSettings {
                format: Some(OutputFormat::Jpeg),
                quality: Some(95),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(low.bytes.len() < high.bytes.len());
    }

    #[test]
    fn webp_quality_75_preserves_display_p3_appearance_when_stripping_metadata() {
        let p3_rgb = [180, 90, 70];
        let srgb = [193, 83, 63];
        let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
        let mut jpeg_bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_bytes, 100)
            .write_image(
                &p3_rgb.repeat(64 * 64),
                64,
                64,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        let mut jpeg = Jpeg::from_bytes(jpeg_bytes.into()).unwrap();
        jpeg.set_icc_profile(Some(profile.clone().into()));
        let source = jpeg.encoder().bytes();

        let assert_color = |bytes: &[u8], expected: [u8; 3]| {
            let decoded = image::load_from_memory(bytes).unwrap().into_rgb8();
            let actual = decoded
                .get_pixel(decoded.width() / 2, decoded.height() / 2)
                .0;
            assert!(
                actual
                    .into_iter()
                    .zip(expected)
                    .all(|(a, b)| a.abs_diff(b) <= 3),
                "expected {expected:?}, got {actual:?}",
            );
        };
        for metadata in [
            MetadataPolicy::Strip,
            MetadataPolicy::ColorProfile,
            MetadataPolicy::Preserve,
        ] {
            let result = compress(
                &source,
                &EncodeSettings {
                    format: Some(OutputFormat::Webp),
                    quality: Some(75),
                    metadata,
                    ..Default::default()
                },
            )
            .unwrap();
            let output_profile = read_profile(&result.bytes, OutputFormat::Webp);
            if metadata == MetadataPolicy::Strip {
                assert!(output_profile.is_none());
                assert_color(&result.bytes, srgb);
            } else {
                assert_eq!(output_profile.as_deref(), Some(profile.as_slice()));
                assert_color(&result.bytes, p3_rgb);
            }
            assert_color(&result.thumbnail, srgb);
        }
    }

    #[test]
    fn color_profile_policy_is_enforced_in_output_containers() {
        let mut png = Png::from_bytes(fixture().into()).unwrap();
        png.set_icc_profile(Some(vec![1, 2, 3, 4].into()));
        let input = png.encoder().bytes();
        for format in [OutputFormat::Jpeg, OutputFormat::Png, OutputFormat::Webp] {
            let stripped = compress(
                &input,
                &EncodeSettings {
                    format: Some(format),
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(read_profile(&stripped.bytes, format).is_none());
            let kept = compress(
                &input,
                &EncodeSettings {
                    format: Some(format),
                    metadata: crate::domain::MetadataPolicy::ColorProfile,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(
                read_profile(&kept.bytes, format).unwrap().as_ref(),
                &[1, 2, 3, 4]
            );
        }
    }

    #[test]
    fn keep_metadata_transfers_gps_and_xmp_without_double_rotation() {
        use image::metadata::Orientation;
        use img_parts::{
            ImageEXIF,
            jpeg::{
                JpegSegment,
                markers::{APP1, COM},
            },
            png::PngChunk,
        };

        // Little-endian TIFF with Orientation=6 and synthetic GPS coordinates.
        let mut exif = vec![
            73, 73, 42, 0, 8, 0, 0, 0, // TIFF header and IFD0 offset
            2, 0, // IFD0 entry count
            0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, // Orientation
            0x25, 0x88, 4, 0, 1, 0, 0, 0, 38, 0, 0, 0, // GPS IFD offset
            0, 0, 0, 0, // No next IFD
            4, 0, // GPS entry count
            1, 0, 2, 0, 2, 0, 0, 0, b'N', 0, 0, 0, // Latitude reference
            2, 0, 5, 0, 3, 0, 0, 0, 92, 0, 0, 0, // Latitude rationals offset
            3, 0, 2, 0, 2, 0, 0, 0, b'E', 0, 0, 0, // Longitude reference
            4, 0, 5, 0, 3, 0, 0, 0, 116, 0, 0, 0, // Longitude rationals offset
            0, 0, 0, 0, // No next GPS IFD
        ];
        for value in [55_u32, 1, 0, 1, 0, 1, 37, 1, 0, 1, 0, 1] {
            exif.extend(value.to_le_bytes());
        }
        let xmp = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/" dc:creator="TinySquosh test"/></rdf:RDF></x:xmpmeta>"#;
        let jpeg = compress(
            &fixture(),
            &EncodeSettings {
                format: Some(OutputFormat::Jpeg),
                ..Default::default()
            },
        )
        .unwrap();
        let mut input = Jpeg::from_bytes(jpeg.bytes.into()).unwrap();
        input.set_exif(Some(exif.clone().into()));
        input.set_icc_profile(Some(vec![1, 2, 3, 4].into()));
        input.segments_mut().insert(
            1,
            JpegSegment::new_with_contents(
                APP1,
                [b"http://ns.adobe.com/xap/1.0/\0".as_slice(), xmp]
                    .concat()
                    .into(),
            ),
        );
        input.segments_mut().insert(
            2,
            JpegSegment::new_with_contents(
                COM,
                img_parts::Bytes::from_static(b"TinySquosh fixture comment"),
            ),
        );
        let input = input.encoder().bytes();
        assert_eq!(
            Orientation::from_exif_chunk(&exif),
            Some(Orientation::Rotate90)
        );
        exif[18] = 1;

        for format in [OutputFormat::Jpeg, OutputFormat::Png, OutputFormat::Webp] {
            let settings = EncodeSettings {
                format: Some(format),
                metadata: MetadataPolicy::Preserve,
                width: Some(32),
                ..Default::default()
            };
            let result = compress(&input, &settings).unwrap();
            let decoded = image::load_from_memory(&result.bytes).unwrap();
            assert_eq!((decoded.width(), decoded.height()), (32, 48));
            assert_eq!((result.source_width, result.source_height), (64, 96));
            let bytes: img_parts::Bytes = result.bytes.into();
            let metadata = match format {
                OutputFormat::Jpeg => Jpeg::from_bytes(bytes.clone()).unwrap().exif(),
                OutputFormat::Png => Png::from_bytes(bytes.clone()).unwrap().exif(),
                OutputFormat::Webp => WebP::from_bytes(bytes.clone()).unwrap().exif(),
            }
            .unwrap();
            assert_eq!(metadata.as_ref(), exif.as_slice());
            assert!(bytes.windows(xmp.len()).any(|window| window == xmp));
            if format == OutputFormat::Jpeg {
                let jpeg = Jpeg::from_bytes(bytes.clone()).unwrap();
                assert_eq!(
                    jpeg.segment_by_marker(COM).unwrap().contents().as_ref(),
                    b"TinySquosh fixture comment"
                );
            }
            assert_eq!(
                read_profile(&bytes, format).unwrap().as_ref(),
                &[1, 2, 3, 4]
            );
            assert!(
                WebP::from_bytes(result.thumbnail.into())
                    .unwrap()
                    .exif()
                    .is_none()
            );

            for policy in [MetadataPolicy::Strip, MetadataPolicy::ColorProfile] {
                let result = compress(
                    &input,
                    &EncodeSettings {
                        metadata: policy,
                        ..settings.clone()
                    },
                )
                .unwrap();
                assert!(!result.bytes.windows(xmp.len()).any(|window| window == xmp));
                let bytes = result.bytes.into();
                let metadata = match format {
                    OutputFormat::Jpeg => Jpeg::from_bytes(bytes).unwrap().exif(),
                    OutputFormat::Png => Png::from_bytes(bytes).unwrap().exif(),
                    OutputFormat::Webp => WebP::from_bytes(bytes).unwrap().exif(),
                };
                assert!(metadata.is_none());
            }
        }

        // PNG text chunks survive PNG recompression even when they're not XMP.
        let mut png = Png::from_bytes(fixture().into()).unwrap();
        png.chunks_mut().insert(
            1,
            PngChunk::new(
                *b"tEXt",
                img_parts::Bytes::from_static(b"Author\0TinySquosh test"),
            ),
        );
        let settings = EncodeSettings {
            metadata: MetadataPolicy::Preserve,
            ..Default::default()
        };
        let output = compress(&png.encoder().bytes(), &settings).unwrap();
        let output = Png::from_bytes(output.bytes.into()).unwrap();
        assert_eq!(
            output.chunk_by_type(*b"tEXt").unwrap().contents().as_ref(),
            b"Author\0TinySquosh test"
        );
    }

    #[test]
    fn compressed_png_xmp_survives_webp_and_reports_jpegs_smaller_limit() {
        use img_parts::{
            png::PngChunk,
            webp::{CHUNK_VP8X, CHUNK_XMP},
        };

        let mut png = Png::from_bytes(fixture().into()).unwrap();
        let mut xmp = b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>".to_vec();
        xmp.resize(66_000, b' ');
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&xmp, 6);
        png.chunks_mut().insert(
            1,
            PngChunk::new(
                *b"iTXt",
                [b"XML:com.adobe.xmp\0\x01\0\0\0".as_slice(), &compressed]
                    .concat()
                    .into(),
            ),
        );
        let input = png.encoder().bytes();
        let mut settings = EncodeSettings {
            format: Some(OutputFormat::Webp),
            metadata: MetadataPolicy::Preserve,
            ..Default::default()
        };
        let webp = compress(&input, &settings).unwrap().bytes;
        let parsed = WebP::from_bytes(webp.clone().into()).unwrap();
        assert_eq!(
            parsed
                .chunk_by_id(CHUNK_XMP)
                .unwrap()
                .content()
                .data()
                .unwrap()
                .as_ref(),
            xmp
        );
        assert_ne!(
            parsed
                .chunk_by_id(CHUNK_VP8X)
                .unwrap()
                .content()
                .data()
                .unwrap()[0]
                & 0x04,
            0
        );
        settings.format = Some(OutputFormat::Jpeg);
        assert!(
            compress(&webp, &settings)
                .unwrap_err()
                .to_string()
                .contains("JPEG segment limit")
        );
    }
}
