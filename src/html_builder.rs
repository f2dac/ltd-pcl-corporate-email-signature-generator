//! Gmail-safe signature HTML: nested tables and inline CSS only.
//! Output is byte-for-byte equal to the original page (see tests/golden.rs).
use crate::{
    models::{SignatureConfig, is_hex, rgb},
    presets::PRESETS,
};

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Saved configs are untrusted: only let web links through (no `javascript:`).
fn web_url(s: &str) -> &str {
    let l = s.to_ascii_lowercase();
    if l.starts_with("https://") || l.starts_with("http://") {
        s
    } else {
        ""
    }
}

fn img_url(s: &str) -> &str {
    let data = ["png", "jpeg", "webp", "gif"]
        .iter()
        .any(|t| s.starts_with(&format!("data:image/{t};base64,")));
    if data { s } else { web_url(s) }
}

fn mix(hex: &str, t: f64) -> String {
    let [r, g, b] = rgb(hex).map(|v| (v as f64 + (255.0 - v as f64) * t).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn is_light(hex: &str) -> bool {
    let [r, g, b] = rgb(hex).map(|v| v as f64);
    (r * 299.0 + g * 587.0 + b * 114.0) / 1000.0 > 150.0
}

fn tel(s: &str) -> String {
    let d: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    format!("tel:{d}")
}

fn pretty(u: &str) -> &str {
    let u = u
        .strip_prefix("https://")
        .or(u.strip_prefix("http://"))
        .unwrap_or(u);
    u.strip_suffix('/').unwrap_or(u)
}

fn lnk(h: &str, t: &str, c: &str) -> String {
    format!(
        r#"<a href="{}" style="color:{c};text-decoration:none">{}</a>"#,
        esc(h),
        esc(t)
    )
}

fn img(src: &str, alt: &str, w: u32, h: u32, extra: &str) -> String {
    if src.is_empty() {
        return String::new();
    }
    let (attr, css) = if h > 0 {
        (format!(r#" height="{h}""#), format!("{h}px"))
    } else {
        (String::new(), "auto".into())
    };
    format!(
        r#"<img src="{}" alt="{}" width="{w}"{attr} style="display:block;width:{w}px;height:{css};border:0;{extra}">"#,
        esc(src),
        esc(alt)
    )
}

fn opt(show: bool, f: impl FnOnce() -> String) -> String {
    if show { f() } else { String::new() }
}

const TABLE: &str = r#"<table cellpadding="0" cellspacing="0" border="0""#;

/// Sanitized config plus derived styles.
struct D {
    c: SignatureConfig,
    a: String,
    g: String,
    l: String,
    f: String,
    rad: &'static str,
    show: bool,
}

#[rustfmt::skip]
impl D {
    fn new(src: &SignatureConfig) -> Self {
        let mut c = src.clone();
        for s in [
            &mut c.closing, &mut c.name, &mut c.title, &mut c.phone, &mut c.email, &mut c.website,
            &mut c.facebook, &mut c.linkedin, &mut c.co_th, &mut c.co_en, &mut c.tax_id, &mut c.address,
            &mut c.co_phone, &mut c.co_email, &mut c.sign, &mut c.photo, &mut c.logo, &mut c.tagline,
            &mut c.cta, &mut c.disclaimer,
        ] {
            *s = s.trim().to_string();
        }
        for s in [&mut c.website, &mut c.facebook, &mut c.linkedin] {
            *s = web_url(s).to_string();
        }
        for s in [&mut c.sign, &mut c.photo, &mut c.logo] {
            *s = img_url(s).to_string();
        }
        let hex = |v: &str, d: &str| if is_hex(v) { v.to_string() } else { d.to_string() };
        let (a, g) = (hex(&c.accent, "#E30613"), hex(&c.gold, "#F2C14E"));
        let font = match c.font.as_str() {
            "sans" => "Tahoma,Arial,sans-serif",
            "modern" => "'Segoe UI',Helvetica,Arial,sans-serif",
            _ => "Georgia,'Times New Roman',serif",
        };
        let rad = match c.shape.as_str() {
            "rounded" => "10px",
            "round" => "50%",
            _ => "0",
        };
        let show = c.shape != "none";
        Self { l: mix(&a, 0.35), a, g, f: format!("font-family:{font}"), rad, show, c }
    }

    fn photo(&self, size: u32, extra: &str) -> String {
        opt(self.show, || {
            let css = format!("object-fit:cover;border-radius:{};{extra}", self.rad);
            img(&self.c.photo, &self.c.name, size, size, &css)
        })
    }

    /// `pre` + logo + `post`, or nothing without a logo.
    fn logo_in(&self, pre: &str, w: u32, extra: &str, post: &str) -> String {
        opt(!self.c.logo.is_empty(), || format!("{pre}{}{post}", img(&self.c.logo, "Logo", w, 0, extra)))
    }

    fn socials(&self, bg: &str, align: &str) -> String {
        let fg = if is_light(bg) { "#222222" } else { "#ffffff" };
        let cells: String = [(&self.c.facebook, "f"), (&self.c.linkedin, "in"), (&self.c.website, "W")]
            .iter()
            .filter(|(h, _)| !h.is_empty())
            .map(|(h, label)| format!(r#"<td style="padding-right:6px"><a href="{}" target="_blank" style="display:inline-block;width:24px;height:24px;line-height:24px;background:{bg};color:{fg};text-align:center;font:bold 12px Arial,sans-serif;text-decoration:none;border-radius:3px">{label}</a></td>"#, esc(h)))
            .collect();
        let al = opt(!align.is_empty(), || format!(r#" align="{align}""#));
        opt(!cells.is_empty(), || format!("{TABLE}{al}><tr>{cells}</tr></table>"))
    }

    fn name(&self, size: u32, color: &str) -> String {
        format!(r#"<div style="{};font-size:{size}px;font-weight:bold;color:{color};line-height:1.25">{}</div>"#, self.f, esc(&self.c.name))
    }

    fn title(&self, color: &str, size: u32) -> String {
        opt(!self.c.title.is_empty(), || format!(r#"<div style="{};font-size:{size}px;font-style:italic;color:{color};padding-top:2px">{}</div>"#, self.f, esc(&self.c.title)))
    }

    fn co(&self, color: &str, size: u32) -> String {
        opt(!self.c.co_en.is_empty(), || format!(r#"<div style="{};font-size:{size}px;font-weight:bold;color:{color};padding-top:2px">{}</div>"#, self.f, esc(&self.c.co_en)))
    }

    fn tag(&self, color: &str) -> String {
        opt(!self.c.tagline.is_empty(), || format!(r#"<div style="{};font-size:11px;font-style:italic;color:{color};padding-top:3px">{}</div>"#, self.f, esc(&self.c.tagline)))
    }

    /// (label, link) for each filled contact field.
    fn contacts(&self, color: &str, web: &str) -> Vec<(&'static str, String)> {
        let c = &self.c;
        let mut v = vec![];
        if !c.phone.is_empty() {
            v.push(("P", lnk(&tel(&c.phone), &c.phone, color)));
        }
        if !c.email.is_empty() {
            v.push(("E", lnk(&format!("mailto:{}", c.email), &c.email, color)));
        }
        if !c.website.is_empty() {
            v.push(("W", lnk(&c.website, pretty(&c.website), web)));
        }
        v
    }

    fn contact_labels(&self) -> String {
        let rows: Vec<_> = self
            .contacts("#333333", "#333333")
            .into_iter()
            .map(|(l, a)| format!(r#"<b style="color:{}">{l}</b>&nbsp;&nbsp;{a}"#, self.a))
            .collect();
        format!(r#"<div style="{};font-size:12px;line-height:1.85;color:#333333">{}</div>"#, self.f, rows.join("<br>"))
    }

    fn contact_inline(&self, color: &str, sep: &str) -> String {
        let parts: Vec<_> = self.contacts(color, &self.a).into_iter().map(|x| x.1).collect();
        format!(r#"<div style="{};font-size:12px;line-height:1.8;color:{color}">{}</div>"#, self.f, parts.join(sep))
    }

    fn company_text(&self, color: &str) -> String {
        let c = &self.c;
        let mut s = format!(r#"<div style="font-family:Tahoma,Arial,sans-serif;font-size:10px;color:{color};line-height:1.6">"#);
        if !c.co_th.is_empty() {
            s += &format!(r#"<b style="color:#222222;font-size:11px">{}</b><br>"#, esc(&c.co_th));
        }
        if !c.tax_id.is_empty() {
            s += &format!("เลขประจำตัวผู้เสียภาษี {}<br>", esc(&c.tax_id));
        }
        if !c.address.is_empty() {
            s += &format!("{}<br>", esc(&c.address).replace('\n', "<br>"));
        }
        if !c.co_phone.is_empty() {
            s += &format!(r#"<b style="color:{}">M</b>&nbsp; {}&nbsp;&nbsp; "#, self.a, esc(&c.co_phone));
        }
        if !c.co_email.is_empty() {
            s += &format!(r#"<b style="color:{}">E</b>&nbsp; {}"#, self.a, lnk(&format!("mailto:{}", c.co_email), &c.co_email, color));
        }
        s + "</div>"
    }

    fn company_block(&self, w: u32, color: &str) -> String {
        let logo = self.logo_in(r#"<td valign="middle" style="padding-right:12px">"#, w, "", "</td>");
        let text = self.company_text(color);
        format!("\n {TABLE}><tr>\n {logo}\n <td valign=\"middle\">{text}</td>\n </tr></table>")
    }

    fn layout(&self, name: &str) -> String {
        match name {
            "minimal" => self.minimal(),
            "photoLeft" => self.photo_left(),
            "corporate" => self.corporate(),
            "stacked" => self.stacked(),
            "banner" => self.banner(),
            "split" => self.split(),
            "boxed" => self.boxed(),
            "compact" => self.compact(),
            _ => self.classic(),
        }
    }

    fn classic(&self) -> String {
        let (name, title, co, tag) = (self.name(20, &self.a), self.title("#555555", 13), self.co(&self.l, 13), self.tag("#777777"));
        let (labels, soc, photo) = (self.contact_labels(), self.socials(&self.a, ""), self.photo(self.c.photo_size, ""));
        let (g, block) = (&self.g, self.company_block(64, "#555555"));
        format!(r#"
 {TABLE} style="border-collapse:collapse"><tr>
 <td valign="top" style="padding-right:24px">
 {name}{title}{co}{tag}
 <div style="padding-top:8px">{labels}</div>
 <div style="padding-top:8px">{soc}</div>
 </td>
 <td valign="top">{photo}</td>
 </tr></table>
 <div style="padding:14px 0 10px">
 <div style="height:3px;line-height:3px;font-size:0;background:{g}">&nbsp;</div>
 <div style="height:3px;line-height:3px;font-size:0">&nbsp;</div>
 <div style="height:3px;line-height:3px;font-size:0;background:{g}">&nbsp;</div>
 </div>
 {block}"#)
    }

    fn minimal(&self) -> String {
        let c = &self.c;
        let (f, a) = (&self.f, &self.a);
        let (name, tag, title) = (self.name(17, "#111111"), self.tag("#777777"), esc(&c.title));
        let co = opt(!c.co_en.is_empty(), || format!(r#" &nbsp;·&nbsp; <b style="color:{a}">{}</b>"#, esc(&c.co_en)));
        let inline = self.contact_inline("#444444", " &nbsp;|&nbsp; ");
        let links: Vec<_> = [(&c.linkedin, "LinkedIn"), (&c.facebook, "Facebook")]
            .iter()
            .filter(|(u, _)| !u.is_empty())
            .map(|(u, t)| lnk(u, t, a))
            .collect();
        let (links, company) = (links.join(" &nbsp;|&nbsp; "), self.company_text("#888888"));
        format!(r#"
 {name}
 <div style="{f};font-size:12px;color:#666666;padding-top:2px"><i>{title}</i>{co}</div>
 {tag}
 <div style="padding:10px 0"><div style="width:48px;height:2px;line-height:2px;font-size:0;background:{a}">&nbsp;</div></div>
 {inline}
 <div style="{f};font-size:12px;padding-top:2px">
 {links}
 </div>
 <div style="padding-top:10px">{company}</div>"#)
    }

    fn photo_left(&self) -> String {
        let (photo, logo) = (self.photo(self.c.photo_size, ""), self.logo_in(r#"<div style="padding-top:10px">"#, 56, "margin:0 auto", "</div>"));
        let (name, title, co, tag) = (self.name(19, &self.a), self.title("#555555", 13), self.co(&self.l, 13), self.tag("#777777"));
        let (labels, soc, company, g) = (self.contact_labels(), self.socials(&self.a, ""), self.company_text("#777777"), &self.g);
        format!(r#"
 {TABLE} style="border-collapse:collapse"><tr>
 <td valign="top" align="center" style="padding-right:16px">
 {photo}
 {logo}
 </td>
 <td valign="top" style="padding-left:16px;border-left:3px solid {g}">
 {name}{title}{co}{tag}
 <div style="padding-top:8px">{labels}</div>
 <div style="padding-top:8px">{soc}</div>
 <div style="padding-top:10px">{company}</div>
 </td>
 </tr></table>"#)
    }

    fn corporate(&self) -> String {
        let c = &self.c;
        let (f, a, g) = (&self.f, &self.a, &self.g);
        let logo = self.logo_in(r#"<td valign="middle" style="padding-right:12px">"#, 48, "", "</td>");
        let (en, th) = (esc(&c.co_en), esc(&c.co_th));
        let (name, title, tag) = (self.name(17, a), self.title("#555555", 12), self.tag("#777777"));
        let row = |l: &str, pre: &str, post: &str| {
            self.contacts("#333333", "#333333")
                .into_iter()
                .find(|x| x.0 == l)
                .map(|x| format!("{pre}{}{post}", x.1))
                .unwrap_or_default()
        };
        let (phone, email, web) = (row("P", "Tel: ", "<br>"), row("E", "Email: ", "<br>"), row("W", "Web: ", ""));
        let (soc, photo, company) = (self.socials("#555555", ""), self.photo(c.photo_size, ""), self.company_text("#777777"));
        format!(r#"
 {TABLE} width="100%" style="border-collapse:collapse"><tr>
 <td style="border-top:4px solid {a};border-bottom:1px solid {g};padding:10px 0">
 {TABLE}><tr>
 {logo}
 <td valign="middle" style="{f};font-size:14px;font-weight:bold;color:#222222;line-height:1.4">{en}<br><span style="font-size:12px;font-weight:normal;color:#555555">{th}</span></td>
 </tr></table>
 </td></tr></table>
 {TABLE} style="border-collapse:collapse;margin-top:12px"><tr>
 <td valign="top" style="padding-right:18px">
 {name}{title}{tag}
 <div style="{f};font-size:12px;line-height:1.8;padding-top:6px">
 {phone}
 {email}
 {web}
 </div>
 <div style="padding-top:8px">{soc}</div>
 </td>
 <td valign="top">{photo}</td>
 </tr></table>
 <div style="padding-top:12px">{company}</div>"#)
    }

    fn stacked(&self) -> String {
        let c = &self.c;
        let (f, g) = (&self.f, &self.g);
        let photo = opt(self.show, || format!(r#"<tr><td align="center">{}</td></tr>"#, self.photo(90, &format!("margin:0 auto;border:3px solid {g}"))));
        let (name, title, co, tag) = (self.name(18, &self.a), self.title("#555555", 12), self.co(&self.l, 12), self.tag("#777777"));
        let phone = opt(!c.phone.is_empty(), || lnk(&tel(&c.phone), &format!("📞 {}", c.phone), "#333333") + "<br>");
        let email = opt(!c.email.is_empty(), || lnk(&format!("mailto:{}", c.email), &format!("✉ {}", c.email), "#333333") + "<br>");
        let web = opt(!c.website.is_empty(), || lnk(&c.website, &format!("🌐 {}", pretty(&c.website)), &self.a));
        let soc = self.socials(&self.a, "center");
        let logo = self.logo_in(r#"<div style="padding:6px 0">"#, 44, "margin:0 auto", "</div>");
        let company = self.company_text("#777777");
        format!(r#"
 {TABLE} width="100%" style="border-collapse:collapse;max-width:360px;text-align:center">
 {photo}
 <tr><td align="center" style="padding-top:8px">{name}{title}{co}{tag}</td></tr>
 <tr><td align="center" style="{f};font-size:13px;line-height:2;padding-top:6px">
 {phone}
 {email}
 {web}
 </td></tr>
 <tr><td align="center" style="padding:8px 0">{soc}</td></tr>
 <tr><td align="center" style="padding-top:8px;border-top:2px solid {g}">
 {logo}
 {company}
 </td></tr>
 </table>"#)
    }

    fn banner(&self) -> String {
        let (a, g) = (&self.a, &self.g);
        let (name, title, co, tag) = (self.name(18, "#ffffff"), self.title(&mix(a, 0.85), 12), self.co(g, 12), self.tag(&mix(a, 0.75)));
        let photo = opt(self.show, || format!(r#"<td valign="middle" align="right" style="background:{a};padding:8px 12px 8px 0">{}</td>"#, self.photo(72, "border:2px solid #ffffff")));
        let (inline, soc, block) = (self.contact_inline("#333333", " &nbsp;&nbsp; "), self.socials(a, ""), self.company_block(52, "#666666"));
        format!(r#"
 {TABLE} style="border-collapse:collapse"><tr>
 <td valign="middle" style="background:{a};padding:12px 16px">
 {name}{title}{co}{tag}
 </td>
 {photo}
 </tr></table>
 <div style="padding:10px 0;border-bottom:3px solid {g}">
 {inline}
 <div style="padding-top:6px">{soc}</div>
 </div>
 <div style="padding-top:10px">{block}</div>"#)
    }

    fn split(&self) -> String {
        let (a, g) = (&self.a, &self.g);
        let photo = opt(self.show, || format!(r#"<div style="padding-bottom:8px">{}</div>"#, self.photo(90, &format!("margin:0 auto;border:3px solid {g}"))));
        let (name, title, soc) = (self.name(16, "#ffffff"), self.title(&mix(a, 0.8), 11), self.socials(g, "center"));
        let (co, tag, labels, block) = (self.co(a, 14), self.tag("#777777"), self.contact_labels(), self.company_block(44, "#666666"));
        format!(r#"
 {TABLE} style="border-collapse:collapse"><tr>
 <td valign="middle" align="center" style="background:{a};padding:16px 18px;width:170px">
 {photo}
 {name}
 {title}
 <div style="padding-top:8px">{soc}</div>
 </td>
 <td valign="middle" style="padding:6px 0 6px 18px;border-top:3px solid {g};border-bottom:3px solid {g}">
 {co}{tag}
 <div style="padding-top:6px">{labels}</div>
 <div style="padding-top:8px">{block}</div>
 </td>
 </tr></table>"#)
    }

    fn boxed(&self) -> String {
        let (a, g) = (&self.a, &self.g);
        let photo = opt(self.show, || format!(r#"<td valign="middle" style="padding-right:14px">{}</td>"#, self.photo(68, "")));
        let (name, title, co, tag) = (self.name(18, a), self.title("#555555", 12), self.co(&self.l, 12), self.tag("#777777"));
        let (inline, soc) = (self.contact_inline("#444444", " &nbsp;|&nbsp; "), self.socials(a, ""));
        let logo = self.logo_in(r#"<td valign="middle" align="right">"#, 40, "", "</td>");
        let company = self.company_text("#777777");
        format!(r#"
 {TABLE} style="border-collapse:collapse;border:1px solid {g};border-top:4px solid {a}"><tr><td style="padding:14px 16px">
 {TABLE}><tr>
 {photo}
 <td valign="middle">{name}{title}{co}</td>
 </tr></table>
 {tag}
 <div style="height:1px;line-height:1px;font-size:0;background:{g};margin:10px 0">&nbsp;</div>
 {inline}
 {TABLE} width="100%" style="margin-top:8px"><tr>
 <td valign="middle">{soc}</td>
 {logo}
 </tr></table>
 <div style="padding-top:8px">{company}</div>
 </td></tr></table>"#)
    }

    fn compact(&self) -> String {
        let c = &self.c;
        let (f, a, l, g) = (&self.f, &self.a, &self.l, &self.g);
        let photo = opt(self.show, || format!(r#"<td valign="middle" style="padding-right:12px">{}</td>"#, self.photo(56, "")));
        let logo = opt(!self.show, || self.logo_in(r#"<td valign="middle" style="padding-right:12px">"#, 48, "", "</td>"));
        let name = esc(&c.name);
        let title = opt(!c.title.is_empty(), || format!(r#" &nbsp;<i style="color:#555555;font-size:12px">{}</i>"#, esc(&c.title)));
        let co = esc(&c.co_en);
        let tag = opt(!c.tagline.is_empty(), || format!(r#" <span style="font-weight:normal;font-style:italic;color:#777777">— {}</span>"#, esc(&c.tagline)));
        let (inline, soc, block) = (self.contact_inline("#444444", " &nbsp;|&nbsp; "), self.socials(a, ""), self.company_block(40, "#777777"));
        format!(r#"
 {TABLE} style="border-collapse:collapse"><tr>
 {photo}
 {logo}
 <td valign="middle" style="border-left:3px solid {a};padding-left:12px">
 <div style="{f};font-size:15px;color:#222222"><b style="color:{a}">{name}</b>{title}</div>
 <div style="{f};font-size:12px;font-weight:bold;color:{l}">{co}{tag}</div>
 {inline}
 <div style="padding-top:4px">{soc}</div>
 </td>
 </tr></table>
 <div style="padding-top:10px;border-top:1px solid {g};margin-top:10px">{block}</div>"#)
    }
}

#[rustfmt::skip]
pub fn build(cfg: &SignatureConfig) -> String {
    let layout = PRESETS[cfg.preset_index()].layout;
    let d = D::new(cfg);
    let (c, f, g) = (&d.c, &d.f, &d.g);
    let center = layout == "stacked";
    let al = if center { r#" align="center""# } else { "" };
    let sign = opt(!c.closing.is_empty() || !c.sign.is_empty(), || {
        let closing = opt(!c.closing.is_empty(), || format!(r#"<div style="{f};font-size:15px;color:#333333">{}</div>"#, esc(&c.closing)));
        let im = img(&c.sign, "Signature", 160, 0, if center { "margin:0 auto" } else { "" });
        format!("\n <tr><td{al} style=\"padding-bottom:10px\">\n {closing}\n {im}\n </td></tr>")
    });
    let cta = opt(!c.cta.is_empty() && !c.website.is_empty(), || {
        let fg = if is_light(g) { "#222222" } else { "#ffffff" };
        format!("\n <tr><td{al} style=\"padding-top:12px\">\n <a href=\"{}\" target=\"_blank\" style=\"display:inline-block;background:{g};color:{fg};font-family:Tahoma,Arial,sans-serif;font-size:12px;font-weight:bold;text-decoration:none;padding:8px 18px;border-radius:3px\">{}</a>\n </td></tr>", esc(&c.website), esc(&c.cta))
    });
    let disc = opt(!c.disclaimer.is_empty(), || {
        format!("\n <tr><td style=\"padding-top:12px\"><div style=\"font-family:Tahoma,Arial,sans-serif;font-size:9px;color:#999999;line-height:1.5;border-top:1px solid #e5e5e5;padding-top:8px;max-width:560px\">{}</div></td></tr>", esc(&c.disclaimer))
    });
    let body = d.layout(layout);
    collapse(&format!("{TABLE} style=\"border-collapse:collapse;{f};color:#333333;max-width:600px\">{sign}\n <tr><td{al}>{body}</td></tr>{cta}{disc}\n </table>"))
}

/// `.replace(/\n\s+/g, '\n').trim()`
fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut skip = false;
    for ch in s.chars() {
        if skip && ch.is_whitespace() {
            continue;
        }
        skip = ch == '\n';
        out.push(ch);
    }
    out.trim().to_string()
}

pub fn document(cfg: &SignatureConfig) -> String {
    format!(
        r#"<!DOCTYPE html><html><head><meta charset="UTF-8"></head><body>{}</body></html>"#,
        build(cfg)
    )
}
