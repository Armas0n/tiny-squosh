use image::metadata::Orientation;
use img_parts::{
    Bytes, ImageEXIF, ImageICC,
    jpeg::{Jpeg, JpegSegment, markers},
    png::{Png, PngChunk},
    riff::{RiffChunk, RiffContent},
    webp::{CHUNK_XMP, WebP},
};

use crate::{
    domain::{MAX_FILE_BYTES, OutputFormat},
    error::{AppError, Result},
};

pub(crate) const MAX_PROFILE_BYTES: usize = 2 * 1024 * 1024;
const JPEG_SEGMENT_PAYLOAD: usize = u16::MAX as usize - 2;
const JPEG_XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const JPEG_EXTENDED_XMP: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
const PNG_XMP: &[u8] = b"XML:com.adobe.xmp\0";

#[derive(Default)]
pub(crate) struct Metadata {
    pub(crate) profile: Option<Bytes>,
    exif: Option<Bytes>,
    xmp: Option<Bytes>,
    jpeg_extra: Vec<JpegSegment>,
    png_extra: Vec<PngChunk>,
}

fn invalid(error: impl std::fmt::Display) -> AppError {
    AppError::Invalid(format!("Could not preserve image metadata: {error}"))
}

pub fn read_profile(bytes: &[u8], format: OutputFormat) -> Option<Bytes> {
    let bytes = Bytes::copy_from_slice(bytes);
    let profile = match format {
        OutputFormat::Jpeg => Jpeg::from_bytes(bytes).ok()?.icc_profile(),
        OutputFormat::Png => Png::from_bytes(bytes).ok()?.icc_profile(),
        OutputFormat::Webp => WebP::from_bytes(bytes).ok()?.icc_profile(),
    };
    profile.filter(|profile| profile.len() <= MAX_PROFILE_BYTES)
}

impl Metadata {
    pub(crate) fn read(bytes: &[u8], source: OutputFormat, target: OutputFormat) -> Result<Self> {
        let bytes = Bytes::copy_from_slice(bytes);
        let mut metadata = Self::default();
        match source {
            OutputFormat::Jpeg => {
                let jpeg = Jpeg::from_bytes(bytes).map_err(invalid)?;
                metadata.exif = jpeg.exif();
                if target == source {
                    metadata.jpeg_extra.extend(
                        jpeg.segments()
                            .iter()
                            .filter(|segment| {
                                let data = segment.contents();
                                match segment.marker() {
                                    markers::APP1 => {
                                        data.starts_with(JPEG_XMP)
                                            || data.starts_with(JPEG_EXTENDED_XMP)
                                    }
                                    markers::APP13 => data.starts_with(b"Photoshop 3.0\0"),
                                    markers::COM => true,
                                    _ => false,
                                }
                            })
                            .cloned(),
                    );
                } else {
                    metadata.xmp = jpeg.segments_by_marker(markers::APP1).find_map(|segment| {
                        let data = segment.contents();
                        data.starts_with(JPEG_XMP)
                            .then(|| data.slice(JPEG_XMP.len()..))
                    });
                }
            }
            OutputFormat::Png => {
                let png = Png::from_bytes(bytes).map_err(invalid)?;
                metadata.exif = png.exif();
                if target == source {
                    metadata.png_extra.extend(
                        png.chunks()
                            .iter()
                            .filter(|chunk| {
                                matches!(
                                    &chunk.kind(),
                                    b"tEXt" | b"zTXt" | b"iTXt" | b"pHYs" | b"tIME"
                                )
                            })
                            .cloned(),
                    );
                } else {
                    metadata.xmp = read_png_xmp(&png)?;
                }
            }
            OutputFormat::Webp => {
                let webp = WebP::from_bytes(bytes).map_err(invalid)?;
                metadata.exif = webp.exif();
                metadata.xmp = webp
                    .chunk_by_id(CHUNK_XMP)
                    .and_then(|chunk| chunk.content().data())
                    .cloned();
            }
        }
        Ok(metadata)
    }

    // The pixels are baked in display orientation. Normalize only the EXIF tag
    // in the copy so readers don't rotate those pixels a second time.
    pub(crate) fn take_orientation(&mut self) -> Option<Orientation> {
        let exif = self.exif.as_mut()?;
        let orientation = Orientation::from_exif_chunk(exif)?;
        if orientation != Orientation::NoTransforms {
            let mut data = exif.to_vec();
            let _ = Orientation::remove_from_exif_chunk(&mut data);
            *exif = data.into();
        }
        Some(orientation)
    }

    pub(crate) fn attach(mut self, bytes: Vec<u8>, format: OutputFormat) -> Result<Vec<u8>> {
        if self.profile.is_none()
            && self.exif.is_none()
            && self.xmp.is_none()
            && self.jpeg_extra.is_empty()
            && self.png_extra.is_empty()
        {
            return Ok(bytes);
        }
        let encoded = match format {
            OutputFormat::Jpeg => {
                if self
                    .exif
                    .as_ref()
                    .is_some_and(|exif| exif.len() > JPEG_SEGMENT_PAYLOAD - b"Exif\0\0".len())
                    || self
                        .xmp
                        .as_ref()
                        .is_some_and(|xmp| xmp.len() > JPEG_SEGMENT_PAYLOAD - JPEG_XMP.len())
                {
                    return Err(invalid(
                        "EXIF or XMP exceeds the JPEG segment limit. Choose PNG or WebP to keep it.",
                    ));
                }
                let mut jpeg = Jpeg::from_bytes(bytes.into()).map_err(invalid)?;
                jpeg.set_exif(self.exif);
                jpeg.set_icc_profile(self.profile);
                if let Some(xmp) = self.xmp {
                    self.jpeg_extra.push(JpegSegment::new_with_contents(
                        markers::APP1,
                        [JPEG_XMP, xmp.as_ref()].concat().into(),
                    ));
                }
                let pos = jpeg
                    .segments()
                    .iter()
                    .take_while(|segment| segment.marker() == markers::APP0)
                    .count();
                jpeg.segments_mut().splice(pos..pos, self.jpeg_extra);
                jpeg.encoder().bytes()
            }
            OutputFormat::Png => {
                let mut png = Png::from_bytes(bytes.into()).map_err(invalid)?;
                png.set_exif(self.exif);
                png.set_icc_profile(self.profile);
                if let Some(xmp) = self.xmp {
                    // W3C PNG: uncompressed iTXt, method 0, empty language and translated keyword.
                    self.png_extra.push(PngChunk::new(
                        *b"iTXt",
                        [PNG_XMP, &[0; 4], xmp.as_ref()].concat().into(),
                    ));
                }
                png.chunks_mut().splice(1..1, self.png_extra);
                png.encoder().bytes()
            }
            OutputFormat::Webp => {
                let mut webp = WebP::from_bytes(bytes.into()).map_err(invalid)?;
                webp.set_exif(self.exif);
                if let Some(xmp) = self.xmp {
                    webp.chunks_mut()
                        .push(RiffChunk::new(CHUNK_XMP, RiffContent::Data(xmp)));
                }
                // The setter also refreshes VP8X flags, including the XMP bit.
                webp.set_icc_profile(self.profile);
                webp.encoder().bytes()
            }
        };
        Ok(encoded.to_vec())
    }
}

fn read_png_xmp(png: &Png) -> Result<Option<Bytes>> {
    let Some(chunk) = png
        .chunks_by_type(*b"iTXt")
        .find(|chunk| chunk.contents().starts_with(PNG_XMP))
    else {
        return Ok(None);
    };
    let data = chunk.contents();
    let [flag, 0, fields @ ..] = &data[PNG_XMP.len()..] else {
        return Err(invalid("Invalid PNG XMP header."));
    };
    let Some(text) = fields.splitn(3, |byte| *byte == 0).nth(2) else {
        return Err(invalid("Invalid PNG XMP text fields."));
    };
    match flag {
        0 => Ok(Some(data.slice(data.len() - text.len()..))),
        1 => miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(text, MAX_FILE_BYTES as usize)
            .map(|decoded| Some(decoded.into()))
            .map_err(|_| invalid("Compressed PNG XMP is invalid or exceeds 32 MiB.")),
        _ => Err(invalid("Invalid PNG XMP compression flag.")),
    }
}
