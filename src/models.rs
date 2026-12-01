use crate::presets::{PRESETS, Preset};
use serde::{Deserialize, Serialize};

pub const DEFAULT_LOGO: &str =
    "https://f2dac.github.io/ltd-pcl-corporate-email-signature-generator/assets/logo.png";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SignatureConfig {
    pub template: String,
    pub closing: String,
    pub name: String,
    pub title: String,
    pub phone: String,
    pub email: String,
    pub website: String,
    pub facebook: String,
    pub linkedin: String,
    pub co_th: String,
    pub co_en: String,
    pub tax_id: String,
    pub address: String,
    pub co_phone: String,
    pub co_email: String,
    pub sign: String,
    pub photo: String,
    pub logo: String,
    pub accent: String,
    pub gold: String,
    pub font: String,
    pub shape: String,
    pub photo_size: u32,
    pub tagline: String,
    pub cta: String,
    pub disclaimer: String,
}

impl Default for SignatureConfig {
    fn default() -> Self {
        let s = String::new;
        let mut c = Self {
            template: s(),
            closing: "Best Regards,".into(),
            name: "Your Name".into(),
            title: "Job Title".into(),
            phone: s(),
            email: s(),
            website: s(),
            facebook: s(),
            linkedin: s(),
            co_th: "บริษัท เอ.ไอ. แมชชีน จำกัด (สำนักงานใหญ่)".into(),
            co_en: "A.I. MACHINE CO., LTD.".into(),
            tax_id: "0135566015971".into(),
            address: "41/14 ม.12 ต.ลำลูกกา อ.ลำลูกกา จ.ปทุมธานี 12150".into(),
            co_phone: s(),
            co_email: s(),
            sign: s(),
            photo: s(),
            logo: DEFAULT_LOGO.into(),
            accent: s(),
            gold: s(),
            font: s(),
            shape: s(),
            photo_size: 120,
            tagline: s(),
            cta: s(),
            disclaimer: s(),
        };
        c.apply_preset(&PRESETS[0]);
        c
    }
}

impl SignatureConfig {
    pub fn preset_index(&self) -> usize {
        PRESETS
            .iter()
            .position(|p| p.id == self.template)
            .unwrap_or(0)
    }

    pub fn apply_preset(&mut self, p: &Preset) {
        self.template = p.id.into();
        self.accent = p.accent.into();
        self.gold = p.gold.into();
        self.font = p.font.into();
        self.shape = p.shape.into();
        self.tagline = p.tagline.into();
        self.cta = p.cta.into();
        self.disclaimer = p.disclaimer.into();
    }

    pub fn step_preset(&mut self, dir: isize) {
        let n = PRESETS.len() as isize;
        let i = (self.preset_index() as isize + dir).rem_euclid(n);
        self.apply_preset(&PRESETS[i as usize]);
    }

    /// Gmail drops `data:` images on paste.
    pub fn has_embedded_images(&self) -> bool {
        [&self.sign, &self.photo, &self.logo]
            .iter()
            .any(|s| s.starts_with("data:"))
    }

    /// Empty is fine (optional); otherwise exactly 13 digits, dashes/spaces allowed.
    pub fn tax_id_valid(&self) -> bool {
        let t = self.tax_id.trim();
        t.is_empty()
            || (t.chars().filter(char::is_ascii_digit).count() == 13
                && t.chars()
                    .all(|c| c.is_ascii_digit() || c == '-' || c == ' '))
    }
}

pub fn is_hex(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn rgb(c: &str) -> [u8; 3] {
    if !is_hex(c) {
        return [0; 3];
    }
    [1, 3, 5].map(|i| u8::from_str_radix(&c[i..i + 2], 16).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_cycle_both_ways() {
        let mut c = SignatureConfig::default();
        c.step_preset(-1);
        assert_eq!(c.preset_index(), PRESETS.len() - 1);
        c.step_preset(1);
        assert_eq!(c, SignatureConfig::default());
    }

    #[test]
    fn old_saves_missing_fields_still_load() {
        let c: SignatureConfig = serde_json::from_str(r#"{"name":"X"}"#).unwrap();
        assert_eq!((c.name.as_str(), c.photo_size), ("X", 120));
    }

    #[test]
    fn tax_id_and_embedded_rules() {
        let mut c = SignatureConfig::default();
        assert!(c.tax_id_valid() && !c.has_embedded_images());
        c.tax_id = "0-1355-66015-97-1".into();
        assert!(c.tax_id_valid());
        c.tax_id = "123".into();
        c.photo = "data:image/png;base64,AA".into();
        assert!(!c.tax_id_valid() && c.has_embedded_images());
    }

    #[test]
    fn hex_parsing_is_safe() {
        assert_eq!(rgb("#1e286e"), [0x1e, 0x28, 0x6e]);
        assert_eq!(rgb("#é1234"), [0; 3]);
        assert!(!is_hex("red;x:y"));
    }
}
