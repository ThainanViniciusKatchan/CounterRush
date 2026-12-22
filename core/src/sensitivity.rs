use std::f64::consts::PI;

pub const CS2_YAW: f64 = 0.022;
pub const VALORANT_YAW: f64 = 0.07;
pub const R6_BASE_YAW: f64 = 0.018 / PI;
pub const R6_DEFAULT_MULTIPLIER: f64 = 0.02;
pub const CROSSFIRE_YAW: f64 = 0.022;
pub const PUBG_BASE_CONVERTED: f64 = 0.002;
pub const PUBG_EXPONENT_DIVISOR: f64 = 50.0;
pub const PUBG_YAW_FACTOR: f64 = 20.0 / 9.0;
pub const FORTNITE_YAW_PER_PERCENT: f64 = 1.0 / 180.0;

const CM_PER_INCH: f64 = 2.54;
const CM_PER_360_NUMERATOR: f64 = 360.0 * CM_PER_INCH;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceGame {
    Valorant,
    RainbowSixSiege,
    CrossFire,
    Pubg,
    Fortnite,
}

impl SourceGame {
    pub const ALL: [Self; 5] = [
        Self::Valorant,
        Self::RainbowSixSiege,
        Self::CrossFire,
        Self::Pubg,
        Self::Fortnite,
    ];

    pub fn from_index(index: i32) -> Self {
        match index {
            1 => Self::RainbowSixSiege,
            2 => Self::CrossFire,
            3 => Self::Pubg,
            4 => Self::Fortnite,
            _ => Self::Valorant,
        }
    }

    pub fn index(self) -> i32 {
        match self {
            Self::Valorant => 0,
            Self::RainbowSixSiege => 1,
            Self::CrossFire => 2,
            Self::Pubg => 3,
            Self::Fortnite => 4,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Valorant => "Valorant",
            Self::RainbowSixSiege => "Rainbow Six Siege",
            Self::CrossFire => "CrossFire",
            Self::Pubg => "PUBG",
            Self::Fortnite => "Fortnite",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Valorant => "Valorant",
            Self::RainbowSixSiege => "Rainbow Six",
            Self::CrossFire => "CrossFire",
            Self::Pubg => "PUBG",
            Self::Fortnite => "Fortnite",
        }
    }

    pub fn default_sensitivity_text(self) -> &'static str {
        match self {
            Self::Valorant => "0.40",
            Self::RainbowSixSiege => "10",
            Self::CrossFire => "2",
            Self::Pubg => "40",
            Self::Fortnite => "8.0",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SensitivityInput {
    pub source_game: SourceGame,
    pub source_sens: f64,
    pub source_dpi: f64,
    pub target_dpi: f64,
    pub r6_multiplier: f64,
}

impl Default for SensitivityInput {
    fn default() -> Self {
        Self {
            source_game: SourceGame::Valorant,
            source_sens: 0.40,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: R6_DEFAULT_MULTIPLIER,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SensitivityResult {
    pub cs2_sensitivity: f64,
    pub cs2_edpi: f64,
    pub cm_per_360: f64,
    pub in_per_360: f64,
    pub console_command: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitivityValidationError {
    EmptySensitivity,
    InvalidSensitivity,
    NonPositiveSensitivity,
    PubgSensitivityOutOfRange,
    EmptySourceDpi,
    InvalidSourceDpi,
    NonPositiveSourceDpi,
    EmptyTargetDpi,
    InvalidTargetDpi,
    NonPositiveTargetDpi,
    EmptyR6Multiplier,
    InvalidR6Multiplier,
    NonPositiveR6Multiplier,
    NonFiniteResult,
}

pub fn parse_positive_f64(raw: &str) -> Result<f64, NumberParseError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(NumberParseError::Empty);
    }
    let normalized = trimmed.replace(',', ".");
    let value = normalized
        .parse::<f64>()
        .map_err(|_| NumberParseError::Invalid)?;
    if !value.is_finite() {
        return Err(NumberParseError::Invalid);
    }
    if value <= 0.0 {
        return Err(NumberParseError::NonPositive);
    }
    Ok(value)
}

pub fn parse_non_negative_f64(raw: &str) -> Result<f64, NumberParseError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(NumberParseError::Empty);
    }
    let normalized = trimmed.replace(',', ".");
    let value = normalized
        .parse::<f64>()
        .map_err(|_| NumberParseError::Invalid)?;
    if !value.is_finite() {
        return Err(NumberParseError::Invalid);
    }
    if value < 0.0 {
        return Err(NumberParseError::NonPositive);
    }
    Ok(value)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberParseError {
    Empty,
    Invalid,
    NonPositive,
}

pub fn parse_sensitivity_input(
    source_game: SourceGame,
    raw_sens: &str,
    raw_source_dpi: &str,
    raw_target_dpi: &str,
    same_dpi: bool,
    raw_r6_multiplier: &str,
) -> Result<SensitivityInput, SensitivityValidationError> {
    let source_sens = match source_game {
        SourceGame::Pubg => parse_non_negative_f64(raw_sens).map_err(|e| match e {
            NumberParseError::Empty => SensitivityValidationError::EmptySensitivity,
            NumberParseError::Invalid => SensitivityValidationError::InvalidSensitivity,
            NumberParseError::NonPositive => SensitivityValidationError::PubgSensitivityOutOfRange,
        })?,
        _ => parse_positive_f64(raw_sens).map_err(|e| match e {
            NumberParseError::Empty => SensitivityValidationError::EmptySensitivity,
            NumberParseError::Invalid => SensitivityValidationError::InvalidSensitivity,
            NumberParseError::NonPositive => SensitivityValidationError::NonPositiveSensitivity,
        })?,
    };

    if source_game == SourceGame::Pubg && source_sens > 100.0 {
        return Err(SensitivityValidationError::PubgSensitivityOutOfRange);
    }

    let source_dpi = parse_positive_f64(raw_source_dpi).map_err(|e| match e {
        NumberParseError::Empty => SensitivityValidationError::EmptySourceDpi,
        NumberParseError::Invalid => SensitivityValidationError::InvalidSourceDpi,
        NumberParseError::NonPositive => SensitivityValidationError::NonPositiveSourceDpi,
    })?;

    let target_dpi = if same_dpi {
        source_dpi
    } else {
        parse_positive_f64(raw_target_dpi).map_err(|e| match e {
            NumberParseError::Empty => SensitivityValidationError::EmptyTargetDpi,
            NumberParseError::Invalid => SensitivityValidationError::InvalidTargetDpi,
            NumberParseError::NonPositive => SensitivityValidationError::NonPositiveTargetDpi,
        })?
    };

    let r6_multiplier = if source_game == SourceGame::RainbowSixSiege {
        parse_positive_f64(raw_r6_multiplier).map_err(|e| match e {
            NumberParseError::Empty => SensitivityValidationError::EmptyR6Multiplier,
            NumberParseError::Invalid => SensitivityValidationError::InvalidR6Multiplier,
            NumberParseError::NonPositive => SensitivityValidationError::NonPositiveR6Multiplier,
        })?
    } else {
        R6_DEFAULT_MULTIPLIER
    };

    Ok(SensitivityInput {
        source_game,
        source_sens,
        source_dpi,
        target_dpi,
        r6_multiplier,
    })
}

fn degrees_per_count(input: &SensitivityInput) -> Result<f64, SensitivityValidationError> {
    let value = match input.source_game {
        SourceGame::Valorant => {
            if !input.source_sens.is_finite() || input.source_sens <= 0.0 {
                return Err(SensitivityValidationError::NonPositiveSensitivity);
            }
            input.source_sens * VALORANT_YAW
        }
        SourceGame::RainbowSixSiege => {
            if !input.source_sens.is_finite() || input.source_sens <= 0.0 {
                return Err(SensitivityValidationError::NonPositiveSensitivity);
            }
            if !input.r6_multiplier.is_finite() || input.r6_multiplier <= 0.0 {
                return Err(SensitivityValidationError::NonPositiveR6Multiplier);
            }
            input.source_sens * R6_BASE_YAW * (input.r6_multiplier / R6_DEFAULT_MULTIPLIER)
        }
        SourceGame::CrossFire => {
            if !input.source_sens.is_finite() || input.source_sens <= 0.0 {
                return Err(SensitivityValidationError::NonPositiveSensitivity);
            }
            input.source_sens * CROSSFIRE_YAW
        }
        SourceGame::Pubg => {
            if !input.source_sens.is_finite() || !(0.0..=100.0).contains(&input.source_sens) {
                return Err(SensitivityValidationError::PubgSensitivityOutOfRange);
            }
            let last_converted =
                PUBG_BASE_CONVERTED * 10.0_f64.powf(input.source_sens / PUBG_EXPONENT_DIVISOR);
            last_converted * PUBG_YAW_FACTOR
        }
        SourceGame::Fortnite => {
            if !input.source_sens.is_finite() || input.source_sens <= 0.0 {
                return Err(SensitivityValidationError::NonPositiveSensitivity);
            }
            input.source_sens * FORTNITE_YAW_PER_PERCENT
        }
    };

    if !value.is_finite() || value <= 0.0 {
        return Err(SensitivityValidationError::NonFiniteResult);
    }
    Ok(value)
}

pub fn format_cs2_sensitivity(value: f64) -> String {
    let text = format!("{value:.4}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn calculate_cs2_sensitivity(
    input: &SensitivityInput,
) -> Result<SensitivityResult, SensitivityValidationError> {
    if !input.source_dpi.is_finite() || input.source_dpi <= 0.0 {
        return Err(SensitivityValidationError::NonPositiveSourceDpi);
    }
    if !input.target_dpi.is_finite() || input.target_dpi <= 0.0 {
        return Err(SensitivityValidationError::NonPositiveTargetDpi);
    }

    let deg_per_count = degrees_per_count(input)?;
    let cm_per_360 = CM_PER_360_NUMERATOR / (input.source_dpi * deg_per_count);
    let in_per_360 = cm_per_360 / CM_PER_INCH;
    let cs2_sensitivity = CM_PER_360_NUMERATOR / (input.target_dpi * cm_per_360 * CS2_YAW);
    let cs2_edpi = input.target_dpi * cs2_sensitivity;

    if !cm_per_360.is_finite()
        || cm_per_360 <= 0.0
        || !in_per_360.is_finite()
        || !cs2_sensitivity.is_finite()
        || cs2_sensitivity <= 0.0
        || !cs2_edpi.is_finite()
    {
        return Err(SensitivityValidationError::NonFiniteResult);
    }

    let formatted_sens = format_cs2_sensitivity(cs2_sensitivity);
    let console_command = format!("sensitivity {formatted_sens}");

    Ok(SensitivityResult {
        cs2_sensitivity,
        cs2_edpi,
        cm_per_360,
        in_per_360,
        console_command,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) {
        assert!(
            (actual - expected).abs() <= tol,
            "{label}: esperado {expected}, obtido {actual} (tol={tol})"
        );
    }

    #[test]
    fn test_valorant_to_cs2() {
        let res = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::Valorant,
            source_sens: 0.40,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: R6_DEFAULT_MULTIPLIER,
        })
        .unwrap();

        assert_close(res.cs2_sensitivity, 1.272727, 1e-4, "Valorant->CS2 sens");
        assert_close(res.cm_per_360, 40.8214, 1e-2, "Valorant cm/360");
        assert_close(res.in_per_360, 16.0714, 1e-2, "Valorant in/360");
        assert_close(res.cs2_edpi, 1018.1818, 1e-2, "Valorant CS2 eDPI");
        assert_eq!(res.console_command, "sensitivity 1.2727");
    }

    #[test]
    fn test_r6_default_and_custom_multiplier() {
        let default_res = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::RainbowSixSiege,
            source_sens: 10.0,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: 0.02,
        })
        .unwrap();

        assert_close(default_res.cs2_sensitivity, 2.60435, 1e-4, "R6->CS2 sens");
        assert_close(default_res.cm_per_360, 19.9491, 1e-2, "R6 cm/360");
        assert_eq!(default_res.console_command, "sensitivity 2.6044");

        let custom_res = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::RainbowSixSiege,
            source_sens: 100.0,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: 0.002,
        })
        .unwrap();

        assert_close(
            custom_res.cs2_sensitivity,
            default_res.cs2_sensitivity,
            1e-6,
            "R6 multiplicador customizado equivalente",
        );
    }

    #[test]
    fn test_crossfire_to_cs2() {
        let res = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::CrossFire,
            source_sens: 2.0,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: R6_DEFAULT_MULTIPLIER,
        })
        .unwrap();

        assert_close(res.cs2_sensitivity, 2.0, 1e-6, "CrossFire->CS2 sens");
        assert_close(res.cm_per_360, 25.9773, 1e-2, "CrossFire cm/360");
        assert_eq!(res.console_command, "sensitivity 2");
    }

    #[test]
    fn test_pubg_exponential_curve() {
        let res_50 = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::Pubg,
            source_sens: 50.0,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: R6_DEFAULT_MULTIPLIER,
        })
        .unwrap();
        assert_close(res_50.cs2_sensitivity, 2.020202, 1e-4, "PUBG 50->CS2 sens");
        assert_close(res_50.cm_per_360, 25.7175, 1e-2, "PUBG 50 cm/360");

        let res_40 = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::Pubg,
            source_sens: 40.0,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: R6_DEFAULT_MULTIPLIER,
        })
        .unwrap();
        assert_close(res_40.cs2_sensitivity, 1.27465, 1e-4, "PUBG 40->CS2 sens");
        assert_close(res_40.cm_per_360, 40.7598, 1e-2, "PUBG 40 cm/360");

        let res_0 = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::Pubg,
            source_sens: 0.0,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: R6_DEFAULT_MULTIPLIER,
        })
        .unwrap();
        assert_close(res_0.cs2_sensitivity, 0.20202, 1e-4, "PUBG 0->CS2 sens");
    }

    #[test]
    fn test_fortnite_percentage_to_cs2() {
        let res = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::Fortnite,
            source_sens: 8.0,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: R6_DEFAULT_MULTIPLIER,
        })
        .unwrap();

        assert_close(res.cs2_sensitivity, 2.020202, 1e-4, "Fortnite 8%->CS2 sens");
        assert_close(res.cm_per_360, 25.7175, 1e-2, "Fortnite 8% cm/360");
        assert_eq!(res.console_command, "sensitivity 2.0202");
    }

    #[test]
    fn test_different_target_dpi_preserves_cm_360() {
        let same_dpi = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::Valorant,
            source_sens: 0.40,
            source_dpi: 800.0,
            target_dpi: 800.0,
            r6_multiplier: R6_DEFAULT_MULTIPLIER,
        })
        .unwrap();

        let doubled_dpi = calculate_cs2_sensitivity(&SensitivityInput {
            source_game: SourceGame::Valorant,
            source_sens: 0.40,
            source_dpi: 800.0,
            target_dpi: 1600.0,
            r6_multiplier: R6_DEFAULT_MULTIPLIER,
        })
        .unwrap();

        assert_close(
            doubled_dpi.cs2_sensitivity,
            same_dpi.cs2_sensitivity / 2.0,
            1e-6,
            "DPI dobrado reduz sens pela metade",
        );
        assert_close(
            doubled_dpi.cm_per_360,
            same_dpi.cm_per_360,
            1e-6,
            "cm/360 permanece idêntico",
        );
        assert_close(
            doubled_dpi.cs2_edpi,
            same_dpi.cs2_edpi,
            1e-6,
            "eDPI CS2 permanece idêntico",
        );
    }

    #[test]
    fn test_parse_comma_decimal_and_validation_errors() {
        let input = parse_sensitivity_input(
            SourceGame::Valorant,
            " 0,45 ",
            "800",
            "1600",
            false,
            "0,02",
        )
        .unwrap();
        assert_close(input.source_sens, 0.45, 1e-9, "Virgula decimal");
        assert_close(input.target_dpi, 1600.0, 1e-9, "Target DPI");

        assert_eq!(
            parse_sensitivity_input(SourceGame::Valorant, "", "800", "800", true, "0.02"),
            Err(SensitivityValidationError::EmptySensitivity)
        );
        assert_eq!(
            parse_sensitivity_input(SourceGame::Valorant, "abc", "800", "800", true, "0.02"),
            Err(SensitivityValidationError::InvalidSensitivity)
        );
        assert_eq!(
            parse_sensitivity_input(SourceGame::Valorant, "0", "800", "800", true, "0.02"),
            Err(SensitivityValidationError::NonPositiveSensitivity)
        );
        assert_eq!(
            parse_sensitivity_input(SourceGame::Pubg, "101", "800", "800", true, "0.02"),
            Err(SensitivityValidationError::PubgSensitivityOutOfRange)
        );
        assert_eq!(
            parse_sensitivity_input(SourceGame::Pubg, "-1", "800", "800", true, "0.02"),
            Err(SensitivityValidationError::PubgSensitivityOutOfRange)
        );
        assert_eq!(
            parse_sensitivity_input(SourceGame::RainbowSixSiege, "10", "800", "800", true, "0"),
            Err(SensitivityValidationError::NonPositiveR6Multiplier)
        );
        assert_eq!(
            parse_sensitivity_input(SourceGame::Fortnite, "8", "0", "800", true, "0.02"),
            Err(SensitivityValidationError::NonPositiveSourceDpi)
        );
        assert_eq!(
            parse_sensitivity_input(SourceGame::Fortnite, "8", "800", "-400", false, "0.02"),
            Err(SensitivityValidationError::NonPositiveTargetDpi)
        );
    }
}
