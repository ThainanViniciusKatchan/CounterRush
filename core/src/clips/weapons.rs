#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponCategory {
    Rifle,
    Pistol,
    SmgHeavy,
    Knife,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cs2WeaponInfo {
    pub id: &'static str,
    pub display_name: &'static str,
    pub short_tag: &'static str,
    pub category: WeaponCategory,
}

pub const CS2_WEAPONS: &[Cs2WeaponInfo] = &[
    // Rifles e Snipers
    Cs2WeaponInfo { id: "weapon_ak47", display_name: "AK-47", short_tag: "ak47", category: WeaponCategory::Rifle },
    Cs2WeaponInfo { id: "weapon_m4a1_silencer", display_name: "M4A1-S", short_tag: "m4a1s", category: WeaponCategory::Rifle },
    Cs2WeaponInfo { id: "weapon_m4a1", display_name: "M4A4", short_tag: "m4a4", category: WeaponCategory::Rifle },
    Cs2WeaponInfo { id: "weapon_awp", display_name: "AWP", short_tag: "awp", category: WeaponCategory::Rifle },
    Cs2WeaponInfo { id: "weapon_ssg08", display_name: "SSG 08", short_tag: "ssg08", category: WeaponCategory::Rifle },
    Cs2WeaponInfo { id: "weapon_famas", display_name: "FAMAS", short_tag: "famas", category: WeaponCategory::Rifle },
    Cs2WeaponInfo { id: "weapon_galilar", display_name: "Galil AR", short_tag: "galil", category: WeaponCategory::Rifle },
    Cs2WeaponInfo { id: "weapon_aug", display_name: "AUG", short_tag: "aug", category: WeaponCategory::Rifle },
    Cs2WeaponInfo { id: "weapon_sg556", display_name: "SG 553", short_tag: "sg553", category: WeaponCategory::Rifle },
    // Pistolas
    Cs2WeaponInfo { id: "weapon_deagle", display_name: "Desert Eagle", short_tag: "deagle", category: WeaponCategory::Pistol },
    Cs2WeaponInfo { id: "weapon_usp_silencer", display_name: "USP-S", short_tag: "usps", category: WeaponCategory::Pistol },
    Cs2WeaponInfo { id: "weapon_glock", display_name: "Glock-18", short_tag: "glock", category: WeaponCategory::Pistol },
    Cs2WeaponInfo { id: "weapon_p250", display_name: "P250", short_tag: "p250", category: WeaponCategory::Pistol },
    Cs2WeaponInfo { id: "weapon_fiveseven", display_name: "Five-SeveN", short_tag: "fiveseven", category: WeaponCategory::Pistol },
    Cs2WeaponInfo { id: "weapon_tec9", display_name: "Tec-9", short_tag: "tec9", category: WeaponCategory::Pistol },
    Cs2WeaponInfo { id: "weapon_cz75a", display_name: "CZ75-Auto", short_tag: "cz75", category: WeaponCategory::Pistol },
    Cs2WeaponInfo { id: "weapon_revolver", display_name: "R8", short_tag: "r8", category: WeaponCategory::Pistol },
    // SMGs / Escopetas
    Cs2WeaponInfo { id: "weapon_mp9", display_name: "MP9", short_tag: "mp9", category: WeaponCategory::SmgHeavy },
    Cs2WeaponInfo { id: "weapon_mac10", display_name: "MAC-10", short_tag: "mac10", category: WeaponCategory::SmgHeavy },
    Cs2WeaponInfo { id: "weapon_p90", display_name: "P90", short_tag: "p90", category: WeaponCategory::SmgHeavy },
    Cs2WeaponInfo { id: "weapon_ump45", display_name: "UMP-45", short_tag: "ump45", category: WeaponCategory::SmgHeavy },
    Cs2WeaponInfo { id: "weapon_nova", display_name: "Nova", short_tag: "nova", category: WeaponCategory::SmgHeavy },
    Cs2WeaponInfo { id: "weapon_xm1014", display_name: "XM1014", short_tag: "xm1014", category: WeaponCategory::SmgHeavy },
    // Faca
    Cs2WeaponInfo { id: "weapon_knife", display_name: "Faca", short_tag: "knife", category: WeaponCategory::Knife },
];

pub fn normalize_weapon_id(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.starts_with("weapon_knife") || lower == "knife" || lower == "weapon_bayonet" {
        return "weapon_knife".to_string();
    }
    if lower.starts_with("weapon_") {
        lower
    } else if !lower.is_empty() {
        format!("weapon_{lower}")
    } else {
        lower
    }
}

pub fn weapon_display_name(raw: &str) -> String {
    let normalized = normalize_weapon_id(raw);
    if let Some(info) = CS2_WEAPONS.iter().find(|w| w.id == normalized) {
        return info.display_name.to_string();
    }
    raw.trim()
        .strip_prefix("weapon_")
        .unwrap_or(raw.trim())
        .to_ascii_uppercase()
}

pub fn weapon_short_tag(raw: &str) -> String {
    let normalized = normalize_weapon_id(raw);
    if let Some(info) = CS2_WEAPONS.iter().find(|w| w.id == normalized) {
        return info.short_tag.to_string();
    }
    let stripped = normalized.strip_prefix("weapon_").unwrap_or(&normalized);
    stripped
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub fn weapon_matches_filter(weapon_name: Option<&str>, allowed_weapons: &[String]) -> bool {
    if allowed_weapons.is_empty() {
        return true;
    }
    let Some(raw) = weapon_name.filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    let normalized = normalize_weapon_id(raw);
    allowed_weapons
        .iter()
        .any(|allowed| normalize_weapon_id(allowed) == normalized)
}

pub fn weapon_from_short_tag(tag: &str) -> Option<&'static Cs2WeaponInfo> {
    let lower = tag.trim().to_ascii_lowercase();
    CS2_WEAPONS.iter().find(|w| w.short_tag == lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_weapon_normalization_and_knife_variants() {
        assert_eq!(normalize_weapon_id("AK47"), "weapon_ak47");
        assert_eq!(normalize_weapon_id("weapon_awp"), "weapon_awp");
        assert_eq!(normalize_weapon_id("weapon_knife_karambit"), "weapon_knife");
        assert_eq!(normalize_weapon_id("weapon_bayonet"), "weapon_knife");
        assert_eq!(weapon_display_name("weapon_m4a1_silencer"), "M4A1-S");
        assert_eq!(weapon_short_tag("weapon_deagle"), "deagle");
    }

    #[test]
    fn test_weapon_matches_filter() {
        assert!(weapon_matches_filter(Some("weapon_ak47"), &[]));
        assert!(weapon_matches_filter(None, &[]));

        let filter = vec!["weapon_ak47".to_string(), "deagle".to_string()];
        assert!(weapon_matches_filter(Some("weapon_ak47"), &filter));
        assert!(weapon_matches_filter(Some("weapon_deagle"), &filter));
        assert!(!weapon_matches_filter(Some("weapon_awp"), &filter));
        assert!(!weapon_matches_filter(None, &filter));
    }
}
