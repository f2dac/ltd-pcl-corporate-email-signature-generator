use crate::{
    app::Store,
    canvas_utils::{ctx2d, download, new_canvas},
};
use leptos::prelude::*;
use std::f64::consts::TAU;
use wasm_bindgen::JsValue;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, PointerEvent};

#[derive(Clone)]
struct Stroke {
    color: String,
    size: f64,
    pts: Vec<(f64, f64, f64)>, // x, y, pressure
}

/// Quadratic segments with pressure-scaled width, mapped by origin and scale.
fn draw(c: &CanvasRenderingContext2d, s: &Stroke, ox: f64, oy: f64, k: f64) -> Result<(), JsValue> {
    let at = |i: usize| ((s.pts[i].0 - ox) * k, (s.pts[i].1 - oy) * k);
    let mid = |a: (f64, f64), b: (f64, f64)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    c.set_stroke_style_str(&s.color);
    c.set_fill_style_str(&s.color);
    c.set_line_cap("round");
    c.set_line_join("round");
    if s.pts.len() == 1 {
        let (x, y) = at(0);
        c.begin_path();
        c.arc(x, y, s.size * k / 2.0, 0.0, TAU)?;
        c.fill();
    }
    for i in 1..s.pts.len() {
        let (a, b) = (at(i - 1), at(i));
        let from = if i > 1 { mid(at(i - 2), a) } else { a };
        let to = mid(a, b);
        c.set_line_width(s.size * k * (0.55 + s.pts[i].2 * 0.9));
        c.begin_path();
        c.move_to(from.0, from.1);
        c.quadratic_curve_to(a.0, a.1, to.0, to.1);
        c.stroke();
    }
    Ok(())
}

fn redraw(cv: &HtmlCanvasElement, strokes: &[Stroke]) -> Result<(), JsValue> {
    let r = cv.get_bounding_client_rect();
    let dpr = window().device_pixel_ratio();
    let (w, h) = ((r.width() * dpr) as u32, (r.height() * dpr) as u32);
    if cv.width() != w || cv.height() != h {
        cv.set_width(w);
        cv.set_height(h);
    }
    let c = ctx2d(cv)?;
    c.clear_rect(0.0, 0.0, w as f64, h as f64);
    strokes.iter().try_for_each(|s| draw(&c, s, 0.0, 0.0, dpr))
}

/// Cropped to the ink, 2x, transparent PNG. `None` when nothing is drawn.
fn export(strokes: &[Stroke]) -> Option<String> {
    let pts = || strokes.iter().flat_map(|s| &s.pts);
    pts().next()?;
    let pad = strokes.iter().map(|s| s.size * 1.5).fold(0.0, f64::max);
    let x0 = pts().map(|p| p.0).fold(f64::MAX, f64::min) - pad;
    let y0 = pts().map(|p| p.1).fold(f64::MAX, f64::min) - pad;
    let x1 = pts().map(|p| p.0).fold(f64::MIN, f64::max) + pad;
    let y1 = pts().map(|p| p.1).fold(f64::MIN, f64::max) + pad;
    let k = (600.0 / (x1 - x0)).min(2.0);
    let size = |v: f64| (v * k).ceil() as u32;
    let cv = new_canvas(size(x1 - x0), size(y1 - y0)).ok()?;
    let c = ctx2d(&cv).ok()?;
    for s in strokes {
        draw(&c, s, x0, y0, k).ok()?;
    }
    cv.to_data_url_with_type("image/png").ok()
}

#[component]
pub fn SignaturePad() -> impl IntoView {
    let st = expect_context::<Store>();
    let node = NodeRef::<leptos::html::Canvas>::new();
    let strokes = RwSignal::new(Vec::<Stroke>::new());
    let drawing = RwSignal::new(false);
    let color = RwSignal::new("#1e286e".to_string());
    let size = RwSignal::new(3.0f64);
    let empty = Memo::new(move |_| strokes.with(Vec::is_empty));

    let paint = move || {
        if let Some(cv) = node.get() {
            let _ = strokes.with(|s| redraw(&cv, s));
        }
    };
    Effect::new(move |_| paint());
    let resize = window_event_listener(leptos::ev::resize, move |_| untrack(paint));
    on_cleanup(move || resize.remove());

    let pos = move |e: &PointerEvent| {
        let r = node.get_untracked().unwrap().get_bounding_client_rect();
        // Mice report a constant pressure; only pens and touch vary it.
        let p = e.pressure() as f64;
        let mouse = p == 0.0 || e.pointer_type() == "mouse";
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        (x - r.left(), y - r.top(), if mouse { 0.5 } else { p })
    };
    let down = move |e: PointerEvent| {
        e.prevent_default();
        let Some(cv) = node.get_untracked() else {
            return;
        };
        let _ = cv.set_pointer_capture(e.pointer_id());
        drawing.set(true);
        let s = Stroke {
            color: color.get_untracked(),
            size: size.get_untracked(),
            pts: vec![pos(&e)],
        };
        strokes.update(|v| v.push(s));
    };
    let moved = move |e: PointerEvent| {
        if drawing.get_untracked() {
            let p = pos(&e);
            strokes.update(|v| {
                if let Some(s) = v.last_mut() {
                    s.pts.push(p);
                }
            });
        }
    };
    let up = move |_: PointerEvent| drawing.set(false);
    let png = move || {
        let url = strokes.with_untracked(|s| export(s));
        if url.is_none() {
            st.say("Draw your signature first");
        }
        url
    };
    let undo = move |_| {
        strokes.update(|s| {
            s.pop();
        })
    };
    let apply = move |_| {
        if let Some(u) = png() {
            st.set_image("sign", u)
        }
    };
    let save = move |_| {
        if let Some(u) = png() {
            let _ = download(&u, "my-signature.png");
        }
    };

    view! {
        <div class="space-y-2">
            <p class="text-sm font-semibold">"Draw your signature"</p>
            <div class="relative border border-base-300 rounded-box bg-white">
                <canvas node_ref=node id="pad" class="block w-full h-44 touch-none cursor-crosshair"
                    on:pointerdown=down on:pointermove=moved on:pointerup=up on:pointercancel=up></canvas>
                <Show when=move || empty.get()>
                    <p class="absolute inset-x-0 top-1/2 text-center text-sm text-gray-500 pointer-events-none">
                        "Sign here with finger, stylus or mouse"
                    </p>
                </Show>
            </div>
            <div class="flex flex-wrap gap-4 items-center text-sm">
                <label class="flex gap-1 items-center">
                    "Pen" <input type="color" prop:value=move || color.get() on:input=move |e| color.set(event_target_value(&e)) />
                </label>
                <label class="flex gap-1 items-center">
                    "Size"
                    <input type="range" class="range range-xs w-24" min="1" max="8" step="0.5" prop:value=move || size.get().to_string()
                        on:input=move |e| size.set(event_target_value(&e).parse().unwrap_or(3.0)) />
                </label>
            </div>
            <div class="flex flex-wrap gap-2">
                <button class="btn btn-sm" on:click=undo>"Undo"</button>
                <button class="btn btn-sm" on:click=move |_| strokes.update(Vec::clear)>"Clear"</button>
                <button class="btn btn-sm btn-primary" on:click=apply>"Use signature"</button>
                <button class="btn btn-sm" on:click=save>"Save PNG"</button>
            </div>
        </div>
    }
}
