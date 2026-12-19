//! Download and upload priorities, with eMule's values and automatic modes.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    VeryLow,
    Low,
    Normal,
    High,
    /// "Release" in eMule's upload list.
    VeryHigh,
    /// Resolved from the file's sources (downloads) or queue (uploads).
    #[default]
    Auto,
}

impl Priority {
    /// From the `FT_DLPRIORITY`/`FT_ULPRIORITY` value in part.met and known.met.
    pub fn from_met(v: u64) -> Self {
        match v {
            0 => Self::Low,
            1 => Self::Normal,
            2 => Self::High,
            3 => Self::VeryHigh,
            4 => Self::VeryLow,
            _ => Self::Auto,
        }
    }

    pub fn to_met(self) -> u8 {
        match self {
            Self::Low => 0,
            Self::Normal => 1,
            Self::High => 2,
            Self::VeryHigh => 3,
            Self::VeryLow => 4,
            Self::Auto => 5,
        }
    }

    /// Automatic download priority: rare files first (eMule's thresholds).
    pub fn download(self, sources: usize) -> Self {
        match self {
            Self::Auto if sources > 100 => Self::Low,
            Self::Auto if sources > 20 => Self::Normal,
            Self::Auto => Self::High,
            // Downloads have three levels only.
            Self::VeryLow => Self::Low,
            Self::VeryHigh => Self::High,
            p => p,
        }
    }

    /// Automatic upload priority: files few people queue for go first.
    pub fn upload(self, queued: usize) -> Self {
        match self {
            Self::Auto if queued > 20 => Self::Low,
            Self::Auto if queued > 1 => Self::Normal,
            Self::Auto => Self::High,
            p => p,
        }
    }

    /// Upload queue score multiplier of a resolved priority.
    pub fn upload_weight(self) -> f32 {
        match self {
            Self::VeryHigh => 1.8,
            Self::High => 0.9,
            Self::Low => 0.6,
            Self::VeryLow => 0.2,
            Self::Normal | Self::Auto => 0.7,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn met_values_and_auto() {
        for p in [
            Priority::VeryLow,
            Priority::Low,
            Priority::Normal,
            Priority::High,
            Priority::VeryHigh,
            Priority::Auto,
        ] {
            assert_eq!(Priority::from_met(p.to_met().into()), p);
        }
        assert_eq!(Priority::Auto.download(5), Priority::High);
        assert_eq!(Priority::Auto.download(50), Priority::Normal);
        assert_eq!(Priority::Auto.download(500), Priority::Low);
        assert_eq!(Priority::VeryHigh.download(0), Priority::High);
        assert_eq!(Priority::Auto.upload(30), Priority::Low);
        assert_eq!(Priority::Low.upload(0), Priority::Low);
    }
}
