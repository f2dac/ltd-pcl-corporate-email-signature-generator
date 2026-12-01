//! Parity with the original JavaScript page, plus output-safety checks.
use email_sig_gen::{html_builder::build, models::SignatureConfig, presets::PRESETS};
use serde_json::Value;

#[rustfmt::skip]
fn config(id: &str, variant: &str, g: &Value) -> SignatureConfig {
    let f = |k: &str| match variant {
        "blank" if k == "name" => "Solo".to_string(),
        "blank" => String::new(),
        _ => g["full"][k].as_str().unwrap().to_string(),
    };
    let i = |k: &str| match variant {
        "noimg" => String::new(),
        _ => g["images"][k].as_str().unwrap().to_string(),
    };
    let mut c = SignatureConfig {
        closing: f("closing"), name: f("name"), title: f("title"), phone: f("phone"), email: f("email"),
        website: f("website"), facebook: f("facebook"), linkedin: f("linkedin"), co_th: f("coTh"),
        co_en: f("coEn"), tax_id: f("taxId"), address: f("address"), co_phone: f("coPhone"),
        co_email: f("coEmail"), sign: i("sign"), photo: i("photo"), logo: i("logo"),
        ..Default::default()
    };
    c.apply_preset(PRESETS.iter().find(|p| p.id == id).unwrap());
    c
}

#[test]
fn matches_original_page_byte_for_byte() {
    let g: Value = serde_json::from_str(include_str!("golden.json")).unwrap();
    let cases = g["cases"].as_array().unwrap();
    assert_eq!(cases.len(), PRESETS.len() * 3);
    for c in cases {
        let (id, variant) = (c["id"].as_str().unwrap(), c["variant"].as_str().unwrap());
        let want = c["html"].as_str().unwrap();
        assert_eq!(build(&config(id, variant, &g)), want, "{id}/{variant}");
    }
}

#[test]
fn output_is_email_safe() {
    for p in PRESETS {
        let mut c = SignatureConfig::default();
        c.apply_preset(p);
        let h = build(&c);
        for bad in [
            "display:flex",
            "display:grid",
            "<style",
            "<script",
            "class=",
        ] {
            assert!(!h.contains(bad), "{} contains {bad}", p.id);
        }
    }
}

#[test]
fn hostile_config_cannot_inject() {
    for p in PRESETS {
        let x = r#""><script>alert(1)</script>"#;
        let mut c = SignatureConfig {
            name: x.into(),
            title: x.into(),
            address: x.into(),
            closing: x.into(),
            website: "javascript:alert(1)".into(),
            facebook: " JaVaScRiPt:alert(1)".into(),
            photo: r#"https://x/"onerror="alert(1)"#.into(),
            logo: "data:text/html,<b>".into(),
            ..Default::default()
        };
        c.apply_preset(p);
        c.accent = r#"red"onclick="x"#.into();
        let h = build(&c);
        let bads = [
            "<script",
            "javascript:",
            "JaVaScRiPt",
            "\"onerror",
            "data:text",
            "onclick",
        ];
        for bad in bads {
            assert!(!h.contains(bad), "{}: {bad}", p.id);
        }
    }
}
