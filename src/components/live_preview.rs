use crate::{app::Store, canvas_utils as cu};
use email_sig_gen::html_builder;
use leptos::{prelude::*, task::spawn_local};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

const BLOCKED: &str = "Clipboard blocked. Copy from the HTML source below";

async fn copy_rich(html: &str, text: &str) -> Result<(), JsValue> {
    let o = js_sys::Object::new();
    js_sys::Reflect::set(
        &o,
        &"text/html".into(),
        &cu::blob(html, "text/html")?.into(),
    )?;
    js_sys::Reflect::set(
        &o,
        &"text/plain".into(),
        &cu::blob(text, "text/plain")?.into(),
    )?;
    let item = web_sys::ClipboardItem::new_with_record_from_str_to_blob_promise(&o)?;
    let cb = window().navigator().clipboard();
    JsFuture::from(cb.write(&js_sys::Array::of1(&item))).await?;
    Ok(())
}

/// Older browsers: select the preview and use execCommand.
fn copy_selection(el: &web_sys::Node) -> Result<bool, JsValue> {
    let doc = cu::document();
    let range = doc.create_range()?;
    range.select_node_contents(el)?;
    let sel = window().get_selection()?.ok_or("no selection")?;
    sel.remove_all_ranges()?;
    sel.add_range(&range)?;
    let ok = doc
        .unchecked_into::<web_sys::HtmlDocument>()
        .exec_command("copy");
    sel.remove_all_ranges()?;
    ok
}

#[component]
pub fn LivePreview() -> impl IntoView {
    let st = expect_context::<Store>();
    let html = Memo::new(move |_| st.cfg.with(html_builder::build));
    let node = NodeRef::<leptos::html::Div>::new();

    let copy = move |_| {
        let Some(el) = node.get_untracked() else {
            return;
        };
        let (h, text) = (html.get_untracked(), el.inner_text());
        spawn_local(async move {
            let ok = copy_rich(&h, &text).await.is_ok() || copy_selection(&el).unwrap_or(false);
            st.say(if ok {
                "Signature copied. Paste it into Gmail’s signature box"
            } else {
                BLOCKED
            });
        });
    };
    let copy_html = move |_| {
        spawn_local(async move {
            let cb = window().navigator().clipboard();
            let done = JsFuture::from(cb.write_text(&html.get_untracked())).await;
            st.say(if done.is_ok() {
                "HTML code copied"
            } else {
                BLOCKED
            });
        });
    };
    let download = move |_| {
        let doc = st.cfg.with_untracked(html_builder::document);
        let done = cu::blob(&doc, "text/html")
            .and_then(|b| web_sys::Url::create_object_url_with_blob(&b))
            .and_then(|u| cu::download(&u, "email-signature.html"));
        st.say(if done.is_ok() {
            "Downloaded"
        } else {
            "Download failed"
        });
    };

    view! {
        <section class="card bg-base-100 p-5">
            <div class="flex flex-wrap gap-2 mb-4">
                <button class="btn btn-primary" on:click=copy>"Copy signature (for Gmail)"</button>
                <button class="btn" on:click=copy_html>"Copy HTML code"</button>
                <button class="btn" on:click=download>"Download .html"</button>
            </div>
            <div class="border border-base-300 rounded-box p-6 overflow-auto bg-white">
                <p class="text-xs text-gray-500 border-b border-base-300 pb-3 mb-4">
                    "Hi Khun Somchai," <br /> <br /> "Please find the quotation attached."
                </p>
                // Every value is escaped and URLs are allow-listed in html_builder.
                <div id="preview" node_ref=node inner_html=move || html.get()></div>
            </div>
            <Show when=move || st.cfg.with(|c| c.has_embedded_images())>
                <div role="alert" id="embedded-warning" class="alert alert-warning mt-4 text-sm">
                    "Some images are embedded (data:) and Gmail removes those on paste. Sign in to host them automatically, or use public image URLs."
                </div>
            </Show>
            <details class="mt-4">
                <summary class="cursor-pointer text-sm font-semibold">"HTML source"</summary>
                <pre id="source" class="mt-2 max-h-56 overflow-auto text-xs whitespace-pre-wrap break-all bg-base-200 p-3 rounded-box">
                    {move || html.get()}
                </pre>
            </details>
        </section>
    }
}
