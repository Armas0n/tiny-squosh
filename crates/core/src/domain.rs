use std::{
    collections::HashSet,
    time::{SystemTime, UNIX_EPOCH},
};

use caseless::Caseless;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::error::{AppError, Result};

pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_PIXELS: u64 = 24_000_000;
pub const MAX_DIMENSION: u32 = 16_384;
pub const MAX_BATCH: usize = 100;
pub const MAX_IMAGES: usize = 250;
pub const MAX_BATCH_BYTES: u64 = 512 * 1024 * 1024;
pub const WORKERS: usize = 2;

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Jpeg,
    Png,
    Webp,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }
    pub fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }
    pub fn quality(self) -> u8 {
        match self {
            Self::Jpeg => 80,
            Self::Png => 100,
            Self::Webp => 78,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MetadataPolicy {
    #[default]
    Strip,
    ColorProfile,
    Preserve,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct EncodeSettings {
    pub format: Option<OutputFormat>,
    pub quality: Option<u8>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub lock_aspect: bool,
    pub metadata: MetadataPolicy,
}

impl Default for EncodeSettings {
    fn default() -> Self {
        Self {
            format: None,
            quality: None,
            width: None,
            height: None,
            lock_aspect: true,
            metadata: MetadataPolicy::Strip,
        }
    }
}

impl EncodeSettings {
    pub fn validate(&self) -> Result<()> {
        if self.quality.is_some_and(|q| q == 0 || q > 100) {
            return Err(AppError::Invalid(
                "Quality must be between 1 and 100.".into(),
            ));
        }
        for value in [self.width, self.height].into_iter().flatten() {
            if value == 0 || value > MAX_DIMENSION {
                return Err(AppError::Invalid(format!(
                    "Resize dimensions must be between 1 and {MAX_DIMENSION} pixels."
                )));
            }
        }
        Ok(())
    }

    pub fn dimensions(&self, width: u32, height: u32) -> Result<(u32, u32)> {
        self.validate()?;
        validate_dimensions(width, height)?;
        if self.width.is_some_and(|v| v > width) || self.height.is_some_and(|v| v > height) {
            return Err(AppError::Invalid(
                "Upscaling is disabled. Choose dimensions no larger than the original.".into(),
            ));
        }
        let result = if self.lock_aspect {
            let scale = (self.width.map_or(1.0, |v| v as f64 / width as f64))
                .min(self.height.map_or(1.0, |v| v as f64 / height as f64));
            (
                ((width as f64 * scale).round() as u32).max(1),
                ((height as f64 * scale).round() as u32).max(1),
            )
        } else {
            (self.width.unwrap_or(width), self.height.unwrap_or(height))
        };
        validate_dimensions(result.0, result.1)?;
        Ok(result)
    }
}

pub fn validate_dimensions(width: u32, height: u32) -> Result<()> {
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return Err(AppError::Invalid("Image exceeds the 24 megapixel / 16,384 pixel safety limit, or has invalid dimensions.".into()));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageState {
    Queued,
    Processing,
    Ready,
    Failed,
    Cancelled,
}

impl ImageState {
    pub fn can_transition(self, next: Self) -> bool {
        use ImageState::*;
        matches!(
            (self, next),
            (Queued, Processing | Cancelled)
                | (Processing, Ready | Failed | Cancelled | Queued)
                | (Ready | Failed | Cancelled, Queued)
        )
    }
    pub fn active(self) -> bool {
        matches!(self, Self::Queued | Self::Processing)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Processing => "processing",
            Self::Ready => "ready",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

pub fn savings(original: u64, output: u64) -> f64 {
    if original == 0 {
        return 0.0;
    }
    ((original as f64 - output as f64) / original as f64 * 1000.0).round() / 10.0
}

pub fn safe_source_name(source: &str) -> String {
    let name = source.rsplit(['/', '\\']).next().unwrap_or("image");
    let cleaned: String = name
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if "<>:\"|?*".contains(c) { '_' } else { c })
        .take(140)
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').trim();
    if cleaned.is_empty() {
        "image".into()
    } else {
        cleaned.into()
    }
}

#[derive(Default)]
pub struct NameAllocator {
    used: HashSet<String>,
}

fn portable_export_stem(original: &str) -> String {
    let source = safe_source_name(original);
    let stem = source
        .rsplit_once('.')
        .map_or(source.as_str(), |(stem, _)| stem);
    let stem: String = stem.chars().take(100).collect();
    let reserved = stem.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(reserved.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (reserved.len() == 4
            && (reserved.starts_with("COM") || reserved.starts_with("LPT"))
            && reserved.ends_with(['1', '2', '3', '4', '5', '6', '7', '8', '9']))
    {
        return format!("image-{stem}");
    }
    if stem.trim().is_empty() {
        return "image".into();
    }
    stem
}

impl NameAllocator {
    pub fn allocate(&mut self, original: &str, format: OutputFormat) -> String {
        let stem = portable_export_stem(original);
        let extension = format.extension();
        let mut index = 1;
        loop {
            let ending = if index == 1 {
                format!("-optimized.{extension}")
            } else {
                format!("-optimized-{index}.{extension}")
            };
            let mut end = stem.len().min(255 - ending.len());
            while !stem.is_char_boundary(end) {
                end -= 1;
            }
            let name = format!("{}{ending}", &stem[..end]);
            let collision_key: String = name.nfd().default_case_fold().nfd().collect();
            if self.used.insert(collision_key) {
                return name;
            }
            index += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_preserves_ratio_and_refuses_upscaling() {
        let mut settings = EncodeSettings {
            width: Some(600),
            ..Default::default()
        };
        assert_eq!(settings.dimensions(1200, 800).unwrap(), (600, 400));
        settings.width = Some(2400);
        assert!(settings.dimensions(1200, 800).is_err());
    }

    #[test]
    fn resize_box_fits_both_limits_when_aspect_locked() {
        let settings = EncodeSettings {
            width: Some(600),
            height: Some(200),
            ..Default::default()
        };
        assert_eq!(settings.dimensions(1200, 800).unwrap(), (300, 200));
    }

    #[test]
    fn pixel_and_byte_limits_are_checked_before_decoding() {
        assert!(validate_dimensions(16_000, 16_000).is_err());
        assert!(validate_dimensions(0, 100).is_err());
        assert!(validate_dimensions(6000, 4000).is_ok());
        assert!(validate_dimensions(16_385, 1).is_err());
    }

    #[test]
    fn export_names_fit_a_filesystem_component_including_collision_suffixes() {
        let mut names = NameAllocator::default();
        let source = format!("{}.png", "猫".repeat(81));
        for index in 1..=12 {
            let name = names.allocate(&source, OutputFormat::Webp);
            assert!(name.len() <= 255);
            let suffix = if index == 1 {
                String::new()
            } else {
                format!("-{index}")
            };
            assert!(name.ends_with(&format!("-optimized{suffix}.webp")));
        }
    }

    #[test]
    fn names_are_portable_and_collisions_are_case_insensitive() {
        let mut names = NameAllocator::default();
        assert_eq!(
            names.allocate("../../Photo.JPG", OutputFormat::Webp),
            "Photo-optimized.webp"
        );
        assert_eq!(
            names.allocate("photo.jpg", OutputFormat::Webp),
            "photo-optimized-2.webp"
        );
        assert_eq!(
            names.allocate("CON.png", OutputFormat::Png),
            "image-CON-optimized.png"
        );
        assert!(
            !names
                .allocate("a\n/..\\b:?.png", OutputFormat::Jpeg)
                .contains(['/', '\\', ':', '?', '\n'])
        );
    }

    #[test]
    fn lifecycle_rejects_invalid_claims_and_allows_explicit_retries() {
        assert!(ImageState::Queued.can_transition(ImageState::Processing));
        assert!(!ImageState::Queued.can_transition(ImageState::Ready));
        assert!(ImageState::Processing.can_transition(ImageState::Cancelled));
        assert!(ImageState::Failed.can_transition(ImageState::Queued));
        assert!(!ImageState::Ready.can_transition(ImageState::Failed));
    }

    #[test]
    fn savings_never_hide_output_growth_or_divide_by_zero() {
        assert_eq!(savings(100, 75), 25.0);
        assert_eq!(savings(100, 125), -25.0);
        assert_eq!(savings(0, 0), 0.0);
    }

    #[test]
    fn quality_and_target_dimensions_are_not_client_side_invariants() {
        let settings = EncodeSettings {
            quality: Some(0),
            ..Default::default()
        };
        assert!(settings.validate().is_err());
        let settings = EncodeSettings {
            width: Some(0),
            ..Default::default()
        };
        assert!(settings.validate().is_err());
    }

    #[test]
    fn zip_names_resolve_unicode_case_and_normalization_collisions() {
        let mut names = NameAllocator::default();
        assert_eq!(
            names.allocate("Σ.png", OutputFormat::Png),
            "Σ-optimized.png"
        );
        assert_eq!(
            names.allocate("ς.png", OutputFormat::Png),
            "ς-optimized-2.png"
        );
        assert_eq!(
            names.allocate("É.png", OutputFormat::Png),
            "É-optimized.png"
        );
        assert_eq!(
            names.allocate("e\u{301}.png", OutputFormat::Png),
            "e\u{301}-optimized-2.png"
        );
    }
}
