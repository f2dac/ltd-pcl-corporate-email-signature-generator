//! In-browser image work: resize, background removal, downloads.
use email_sig_gen::pixels::remove_background;
use wasm_bindgen::{Clamped, JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobPropertyBag, CanvasRenderingContext2d, HtmlAnchorElement, HtmlCanvasElement,
    HtmlImageElement, ImageData, Url,
};

pub fn document() -> web_sys::Document {
    web_sys::window()
        .and_then(|w| w.document())
        .expect("document")
}

pub fn ctx2d(c: &HtmlCanvasElement) -> Result<CanvasRenderingContext2d, JsValue> {
    let ctx = c.get_context("2d")?.ok_or("no 2d context")?;
    Ok(ctx.unchecked_into())
}

pub fn new_canvas(w: u32, h: u32) -> Result<HtmlCanvasElement, JsValue> {
    let c: HtmlCanvasElement = document().create_element("canvas")?.unchecked_into();
    c.set_width(w);
    c.set_height(h);
    Ok(c)
}

/// Resizes an uploaded image and returns a PNG/JPEG data URL.
/// `clean_ink` removes paper and recolors the strokes (signatures only).
pub async fn process_file(
    key: &str,
    file: &Blob,
    clean_ink: Option<String>,
) -> Result<String, JsValue> {
    let url = Url::create_object_url_with_blob(file)?;
    let im = HtmlImageElement::new()?;
    im.set_src(&url);
    let decoded = JsFuture::from(im.decode()).await;
    Url::revoke_object_url(&url)?;
    decoded?;
    let max = match key {
        "sign" => 500.0,
        "logo" => 400.0,
        _ => 300.0,
    };
    let (w, h) = (im.natural_width() as f64, im.natural_height() as f64);
    let k = (max / w.max(h).max(1.0)).min(1.0);
    let (w, h) = ((w * k).round().max(1.0), (h * k).round().max(1.0));
    let c = new_canvas(w as u32, h as u32)?;
    let ctx = ctx2d(&c)?;
    // JPEG and paper removal both need an opaque backdrop.
    if key == "photo" || clean_ink.is_some() {
        ctx.set_fill_style_str("#ffffff");
        ctx.fill_rect(0.0, 0.0, w, h);
    }
    ctx.draw_image_with_html_image_element_and_dw_and_dh(&im, 0.0, 0.0, w, h)?;
    if let Some(ink) = clean_ink {
        let mut px = ctx.get_image_data(0.0, 0.0, w, h)?.data().0;
        remove_background(&mut px, w as usize, h as usize, &ink);
        let out = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&px), w as u32, h as u32)?;
        ctx.put_image_data(&out, 0.0, 0.0)?;
    }
    if key == "photo" {
        c.to_data_url_with_type_and_encoder_options("image/jpeg", &0.85.into())
    } else {
        c.to_data_url_with_type("image/png")
    }
}

pub fn blob(text: &str, mime: &str) -> Result<Blob, JsValue> {
    let opts = BlobPropertyBag::new();
    opts.set_type(mime);
    Blob::new_with_str_sequence_and_options(&js_sys::Array::of1(&text.into()), &opts)
}

pub fn download(href: &str, name: &str) -> Result<(), JsValue> {
    let a: HtmlAnchorElement = document().create_element("a")?.unchecked_into();
    a.set_href(href);
    a.set_download(name);
    a.click();
    Ok(())
}
