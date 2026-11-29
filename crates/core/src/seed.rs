use image::{ImageEncoder, RgbImage};

use crate::{
    domain::{EncodeSettings, OutputFormat},
    engine::{Engine, ImportFile},
    error::{AppError, Result},
    model::ProcessingJob,
};

pub fn sample_image(width: u32, height: u32, style: u8) -> Result<Vec<u8>> {
    let image = RgbImage::from_fn(width, height, |x, y| {
        let u = x as f32 / width as f32;
        let v = y as f32 / height as f32;
        let wave = (u * 12.0 + v * 6.0).sin() * 0.04;
        let color = match style {
            0 => {
                let mountain = 0.68 + (u * 6.0).sin() * 0.12;
                if v > mountain {
                    [40.0 + u * 55.0, 74.0 + u * 48.0, 55.0 + v * 10.0]
                } else if v > 0.6 + (u * 10.0).cos() * 0.1 {
                    [89.0 + u * 30.0, 116.0, 91.0]
                } else {
                    [195.0 - v * 40.0, 211.0 - v * 35.0, 200.0 - v * 10.0]
                }
            }
            1 => {
                let dx = u - 0.5;
                let dy = v - 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                if r < 0.27 {
                    [192.0 + u * 40.0, 110.0 + v * 35.0, 70.0]
                } else {
                    [235.0 - v * 25.0, 217.0 - v * 28.0, 189.0 - v * 25.0]
                }
            }
            _ => {
                if ((u * 8.0).floor() as u32).is_multiple_of(2) {
                    [128.0 + v * 55.0, 151.0 + v * 35.0, 181.0 + v * 30.0]
                } else {
                    [222.0 - v * 35.0, 217.0 - v * 38.0, 200.0 - v * 40.0]
                }
            }
        };
        image::Rgb(color.map(|c| (c + wave * 255.0).clamp(0.0, 255.0) as u8))
    });
    let mut bytes = Vec::new();
    // Intentionally uncompressed PNG: deterministic, locally generated seed data.
    image::codecs::png::PngEncoder::new_with_quality(
        &mut bytes,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::NoFilter,
    )
    .write_image(&image, width, height, image::ExtendedColorType::Rgb8)
    .map_err(|_| AppError::Unavailable("Could not encode a sample image.".into()))?;
    Ok(bytes)
}

pub fn seed(engine: &Engine) -> Result<Vec<ProcessingJob>> {
    let job = engine.submit_bytes(
        "tinysquosh-sample-v2",
        vec![
            ImportFile::new(
                "alpine-study.jpg",
                include_bytes!("../../../public/alpine-study.jpg").to_vec(),
            ),
            ImportFile::new("still-life.png", sample_image(960, 1200, 1)?),
            ImportFile::new("studio-details.png", sample_image(1400, 900, 2)?),
            ImportFile::new(
                "unsupported-notes.txt",
                b"This file exercises the independent failure state.".to_vec(),
            ),
        ],
        EncodeSettings {
            format: Some(OutputFormat::Webp),
            ..Default::default()
        },
        "seed",
    )?;
    Ok(vec![job])
}
