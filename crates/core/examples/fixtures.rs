use std::{fs, path::Path};
use tinysquosh_core::{
    codec,
    domain::{EncodeSettings, OutputFormat},
    seed::sample_image,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = Path::new("tests/fixtures");
    fs::create_dir_all(directory)?;
    for (name, width, height, style) in [
        ("mountain", 1200, 800, 0),
        ("still-life", 960, 1200, 1),
        ("studio", 1400, 900, 2),
    ] {
        let png = sample_image(width, height, style)?;
        let jpeg = codec::compress(
            &png,
            &EncodeSettings {
                format: Some(OutputFormat::Jpeg),
                quality: Some(96),
                ..Default::default()
            },
        )?;
        fs::write(directory.join(format!("{name}.jpg")), jpeg.bytes)?;
        if style == 0 {
            fs::write(directory.join("mountain.png"), png)?;
        }
    }
    fs::write(
        directory.join("unsupported.txt"),
        "This file must fail independently.",
    )?;
    Ok(())
}
