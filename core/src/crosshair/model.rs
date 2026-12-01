use serde::{Deserialize, Serialize};

/// Estilos oficiais de mira do Counter-Strike 2 (ids 0–9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum CrosshairStyle {
    DynamicCross = 0,
    DynamicCircle = 1,
    DynamicCrossLegacy = 2,
    StaticCircle = 3,
    StaticCross = 4,
    StaticCrossShotFeedback = 5,
    DotOnly = 6,
    DynamicQuad = 7,
    StaticSquare = 8,
    StaticQuad = 9,
}

impl CrosshairStyle {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::DynamicCross,
            1 => Self::DynamicCircle,
            2 => Self::DynamicCrossLegacy,
            3 => Self::StaticCircle,
            4 => Self::StaticCross,
            5 => Self::StaticCrossShotFeedback,
            6 => Self::DotOnly,
            7 => Self::DynamicQuad,
            8 => Self::StaticSquare,
            9 => Self::StaticQuad,
            _ => Self::DynamicQuad,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DynamicCross => "Dynamic Cross",
            Self::DynamicCircle => "Dynamic Circle",
            Self::DynamicCrossLegacy => "Dynamic Cross (Legacy)",
            Self::StaticCircle => "Static Circle",
            Self::StaticCross => "Static Cross",
            Self::StaticCrossShotFeedback => "Static Cross (Shot Feedback)",
            Self::DotOnly => "Dot Only",
            Self::DynamicQuad => "Dynamic Quad",
            Self::StaticSquare => "Static Square",
            Self::StaticQuad => "Static Quad",
        }
    }

    pub fn all() -> &'static [CrosshairStyle] {
        &[
            CrosshairStyle::DynamicCross,
            CrosshairStyle::DynamicCircle,
            CrosshairStyle::DynamicCrossLegacy,
            CrosshairStyle::StaticCircle,
            CrosshairStyle::StaticCross,
            CrosshairStyle::StaticCrossShotFeedback,
            CrosshairStyle::DotOnly,
            CrosshairStyle::DynamicQuad,
            CrosshairStyle::StaticSquare,
            CrosshairStyle::StaticQuad,
        ]
    }

    pub fn is_dynamic(self) -> bool {
        matches!(
            self,
            Self::DynamicCross
                | Self::DynamicCircle
                | Self::DynamicCrossLegacy
                | Self::StaticCrossShotFeedback
                | Self::DynamicQuad
        )
    }
}

/// Modo de contorno das linhas da mira.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutlineMode {
    Off = 0,
    Full = 1,
    Half = 2,
}

impl OutlineMode {
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Full,
            2 => Self::Half,
            _ => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Full => "Outline",
            Self::Half => "Half Outline",
        }
    }
}

/// Configuração completa de mira e escopos do Counter-Strike 2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Crosshair {
    pub style: CrosshairStyle,
    pub length: f32,
    pub gap: f32,
    pub thickness: f32,
    pub screen_height: f32,
    pub color_r: u8,
    pub color_g: u8,
    pub color_b: u8,
    pub color_a: u8,
    pub outline: OutlineMode,
    pub outline_r: u8,
    pub outline_g: u8,
    pub outline_b: u8,
    pub outline_a: u8,
    pub outlinethickness: f32,
    pub dot: bool,
    pub t_style: bool,
    pub follow_recoil: bool,
    pub dynamic_spread_limit: f32,
    pub dynamic_splitdist: f32,
    pub dynamic_splitalpha_innermod: f32,
    pub dynamic_splitalpha_outermod: f32,
    pub dynamic_maxdist_splitratio: f32,
    pub sniper_width: f32,
    pub sniper_show_normal_inaccuracy: bool,
    pub friendly_warning: bool,
    pub ironsight_dot_scale: f32,
    pub ironsight_use_crosshair_color: bool,
    pub show_observer_crosshair: i32,
    pub observed_bot_crosshair: i32,
    pub share_code: String,
}

impl Default for Crosshair {
    fn default() -> Self {
        Self {
            style: CrosshairStyle::StaticCross,
            length: 2.0,
            gap: 1.0,
            thickness: 1.0,
            screen_height: 1080.0,
            color_r: 0,
            color_g: 255,
            color_b: 0,
            color_a: 255,
            outline: OutlineMode::Full,
            outline_r: 0,
            outline_g: 0,
            outline_b: 0,
            outline_a: 255,
            outlinethickness: 1.0,
            dot: false,
            t_style: false,
            follow_recoil: true,
            dynamic_spread_limit: 255.0,
            dynamic_splitdist: 3.0,
            dynamic_splitalpha_innermod: 0.0,
            dynamic_splitalpha_outermod: 1.0,
            dynamic_maxdist_splitratio: 1.0,
            sniper_width: 1.0,
            sniper_show_normal_inaccuracy: false,
            friendly_warning: true,
            ironsight_dot_scale: 1.0,
            ironsight_use_crosshair_color: false,
            show_observer_crosshair: 2,
            observed_bot_crosshair: 1,
            share_code: String::new(),
        }
    }
}

fn sanitize_f32(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

impl Crosshair {
    /// Normaliza os campos numéricos para os intervalos válidos do CS2.
    pub fn clamp_fields(&mut self) {
        let defaults = Self::default();
        self.length = sanitize_f32(self.length, 0.0, 32.0, defaults.length);
        self.gap = sanitize_f32(self.gap, -10.0, 128.0, defaults.gap);
        self.thickness = sanitize_f32(self.thickness, 0.0, 32.0, defaults.thickness);
        self.screen_height = sanitize_f32(self.screen_height, 240.0, 4320.0, defaults.screen_height);
        self.outlinethickness =
            sanitize_f32(self.outlinethickness, 0.0, 3.0, defaults.outlinethickness);
        self.dynamic_spread_limit = sanitize_f32(
            self.dynamic_spread_limit,
            0.0,
            255.0,
            defaults.dynamic_spread_limit,
        );
        self.dynamic_splitdist =
            sanitize_f32(self.dynamic_splitdist, 0.0, 127.0, defaults.dynamic_splitdist);
        self.dynamic_splitalpha_innermod = sanitize_f32(
            self.dynamic_splitalpha_innermod,
            0.0,
            1.0,
            defaults.dynamic_splitalpha_innermod,
        );
        self.dynamic_splitalpha_outermod = sanitize_f32(
            self.dynamic_splitalpha_outermod,
            0.3,
            1.0,
            defaults.dynamic_splitalpha_outermod,
        );
        self.dynamic_maxdist_splitratio = sanitize_f32(
            self.dynamic_maxdist_splitratio,
            0.0,
            1.0,
            defaults.dynamic_maxdist_splitratio,
        );
        self.sniper_width = sanitize_f32(self.sniper_width, 0.0, 20.0, defaults.sniper_width);
        self.ironsight_dot_scale =
            sanitize_f32(self.ironsight_dot_scale, 0.1, 2.0, defaults.ironsight_dot_scale);
        self.show_observer_crosshair = self.show_observer_crosshair.clamp(0, 2);
        self.observed_bot_crosshair = self.observed_bot_crosshair.clamp(0, 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crosshair_style_roundtrip_and_fallback() {
        assert_eq!(CrosshairStyle::all().len(), 10);
        for (idx, &style) in CrosshairStyle::all().iter().enumerate() {
            let id = idx as u8;
            assert_eq!(style.as_u8(), id);
            assert_eq!(CrosshairStyle::from_u8(id), style);
            assert!(!style.label().is_empty());
        }
        assert_eq!(CrosshairStyle::from_u8(99), CrosshairStyle::DynamicQuad);
        assert!(CrosshairStyle::DynamicCross.is_dynamic());
        assert!(CrosshairStyle::DynamicCircle.is_dynamic());
        assert!(CrosshairStyle::DynamicCrossLegacy.is_dynamic());
        assert!(CrosshairStyle::StaticCrossShotFeedback.is_dynamic());
        assert!(CrosshairStyle::DynamicQuad.is_dynamic());
        assert!(!CrosshairStyle::StaticCross.is_dynamic());
        assert!(!CrosshairStyle::DotOnly.is_dynamic());
        assert!(!CrosshairStyle::StaticSquare.is_dynamic());
        assert!(!CrosshairStyle::StaticQuad.is_dynamic());
    }

    #[test]
    fn test_outline_mode_roundtrip() {
        assert_eq!(OutlineMode::Off.as_u8(), 0);
        assert_eq!(OutlineMode::Full.as_u8(), 1);
        assert_eq!(OutlineMode::Half.as_u8(), 2);
        assert_eq!(OutlineMode::from_u8(0), OutlineMode::Off);
        assert_eq!(OutlineMode::from_u8(1), OutlineMode::Full);
        assert_eq!(OutlineMode::from_u8(2), OutlineMode::Half);
        assert_eq!(OutlineMode::from_u8(42), OutlineMode::Off);
        assert_eq!(OutlineMode::Half.label(), "Half Outline");
    }

    #[test]
    fn test_crosshair_default_matches_specification() {
        let c = Crosshair::default();
        assert_eq!(c.style, CrosshairStyle::StaticCross);
        assert_eq!(c.length, 2.0);
        assert_eq!(c.gap, 1.0);
        assert_eq!(c.thickness, 1.0);
        assert_eq!(c.screen_height, 1080.0);
        assert_eq!((c.color_r, c.color_g, c.color_b, c.color_a), (0, 255, 0, 255));
        assert_eq!(c.outline, OutlineMode::Full);
        assert_eq!((c.outline_r, c.outline_g, c.outline_b, c.outline_a), (0, 0, 0, 255));
        assert_eq!(c.outlinethickness, 1.0);
        assert!(!c.dot);
        assert!(!c.t_style);
        assert!(c.follow_recoil);
        assert_eq!(c.dynamic_spread_limit, 255.0);
        assert_eq!(c.dynamic_splitdist, 3.0);
        assert_eq!(c.dynamic_splitalpha_innermod, 0.0);
        assert_eq!(c.dynamic_splitalpha_outermod, 1.0);
        assert_eq!(c.dynamic_maxdist_splitratio, 1.0);
        assert_eq!(c.sniper_width, 1.0);
        assert!(!c.sniper_show_normal_inaccuracy);
        assert!(c.friendly_warning);
        assert_eq!(c.ironsight_dot_scale, 1.0);
        assert!(!c.ironsight_use_crosshair_color);
        assert_eq!(c.show_observer_crosshair, 2);
        assert_eq!(c.observed_bot_crosshair, 1);
        assert!(c.share_code.is_empty());
    }

    #[test]
    fn test_clamp_and_json_roundtrip() {
        let mut c = Crosshair {
            length: 999.0,
            gap: -50.0,
            thickness: f32::NAN,
            screen_height: 100.0,
            outlinethickness: 8.0,
            dynamic_splitalpha_outermod: 0.1,
            ironsight_dot_scale: 9.0,
            show_observer_crosshair: 5,
            observed_bot_crosshair: -2,
            ..Crosshair::default()
        };
        c.clamp_fields();
        assert_eq!(c.length, 32.0);
        assert_eq!(c.gap, -10.0);
        assert_eq!(c.thickness, 1.0);
        assert_eq!(c.screen_height, 240.0);
        assert_eq!(c.outlinethickness, 3.0);
        assert_eq!(c.dynamic_splitalpha_outermod, 0.3);
        assert_eq!(c.ironsight_dot_scale, 2.0);
        assert_eq!(c.show_observer_crosshair, 2);
        assert_eq!(c.observed_bot_crosshair, 0);

        let json = serde_json::to_string_pretty(&c).expect("Falha ao serializar Crosshair");
        let back: Crosshair = serde_json::from_str(&json).expect("Falha ao desserializar Crosshair");
        assert_eq!(c, back);
    }
}
