use crate::{
    app::{Store, image_slot},
    canvas_utils::process_file,
};
use leptos::{prelude::*, task::spawn_local};
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;

/// Upload / URL picker for one image; `sign` also offers paper removal.
#[component]
pub fn ImagePicker(field: &'static str, label: &'static str) -> impl IntoView {
    let st = expect_context::<Store>();
    let clean = RwSignal::new(true);
    let ink = RwSignal::new("#1e286e".to_string());
    let is_sign = field == "sign";
    let src = move || image_slot(&mut st.cfg.get(), field).clone();
    let url_value = move || {
        Some(src())
            .filter(|s| !s.starts_with("data:"))
            .unwrap_or_default()
    };

    let on_file = move |ev: web_sys::Event| {
        let input: HtmlInputElement = ev.target().unwrap().unchecked_into();
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return;
        };
        let ink = (is_sign && clean.get_untracked()).then(|| ink.get_untracked());
        input.set_value("");
        spawn_local(async move {
            match process_file(field, &file, ink).await {
                Ok(url) => st.set_image(field, url),
                Err(_) => st.say("That file could not be read as an image"),
            }
        });
    };

    view! {
        <div class="border border-dashed border-base-300 rounded-box p-3 space-y-2">
            <p class="text-sm font-semibold">{label}</p>
            <input type="file" accept="image/*" class="file-input file-input-sm w-full" aria-label=format!("{label} file") on:change=on_file />
            {is_sign.then(|| view! {
                <div class="flex gap-4 items-center text-sm">
                    <label class="flex gap-1 items-center">
                        <input type="checkbox" class="checkbox checkbox-sm" prop:checked=move || clean.get()
                            on:change=move |e| clean.set(event_target_checked(&e)) />
                        "Remove paper background"
                    </label>
                    <label class="flex gap-1 items-center">
                        "Ink" <input type="color" prop:value=move || ink.get() on:input=move |e| ink.set(event_target_value(&e)) />
                    </label>
                </div>
            })}
            <input type="url" class="input input-sm w-full" placeholder="…or public image URL" aria-label=format!("{label} URL")
                prop:value=url_value
                on:input=move |e| { let v = event_target_value(&e); st.edit(|c| *image_slot(c, field) = v) } />
            <Show when=move || !src().is_empty()>
                <div class="flex items-center gap-3">
                    <img src=src alt=label class="max-h-12 max-w-40" />
                    <button class="btn btn-xs" on:click=move |_| st.edit(|c| image_slot(c, field).clear())>"Remove"</button>
                </div>
            </Show>
        </div>
    }
}
