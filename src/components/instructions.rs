use leptos::prelude::*;

#[component]
pub fn Instructions() -> impl IntoView {
    view! {
        <section class="card bg-base-100 p-5">
            <h2 class="font-semibold mb-2">"How to add to Gmail"</h2>
            <ol class="list-decimal pl-5 text-sm leading-relaxed">
                <li>"Click " <b>"Copy signature (for Gmail)"</b> "."</li>
                <li>"Gmail → Settings → See all settings → General → Signature → Create new."</li>
                <li>"Click inside the signature box and press " <b>"Ctrl+V"</b> " (⌘+V on Mac)."</li>
                <li>"Set it as default for new emails and replies, then Save Changes."</li>
            </ol>
        </section>
    }
}
