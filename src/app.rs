use crate::{
    components::{
        image_picker::ImagePicker, instructions::Instructions, live_preview::LivePreview,
        signature_pad::SignaturePad,
    },
    supabase::{self, Session},
};
use codee::string::JsonSerdeCodec;
use email_sig_gen::{
    models::SignatureConfig,
    presets::{PRESETS, Preset},
};
use leptos::{prelude::*, task::spawn_local};
use leptos_use::storage::use_local_storage;
use std::time::Duration;

pub fn image_slot<'a>(c: &'a mut SignatureConfig, key: &str) -> &'a mut String {
    match key {
        "sign" => &mut c.sign,
        "photo" => &mut c.photo,
        _ => &mut c.logo,
    }
}

#[derive(Clone, Copy)]
pub struct Store {
    pub cfg: Signal<SignatureConfig>,
    set: WriteSignal<SignatureConfig>,
    session: RwSignal<Option<Session>>,
    toast: RwSignal<(u32, String)>,
    busy: RwSignal<bool>,
}

impl Store {
    pub fn edit(self, f: impl FnOnce(&mut SignatureConfig)) {
        self.set.update(f);
    }

    pub fn say(self, msg: impl Into<String>) {
        let msg = msg.into();
        self.toast.update(|t| *t = (t.0.wrapping_add(1), msg));
        let id = self.toast.get_untracked().0;
        let hide = move || {
            self.toast.update(|t| {
                if t.0 == id {
                    t.1.clear()
                }
            })
        };
        set_timeout(hide, Duration::from_secs(4));
    }

    fn user_id(self) -> Option<String> {
        self.session
            .with_untracked(|s| s.as_ref().map(|s| s.user.id.clone()))
    }

    /// Shows the image at once; when signed in, swaps in a hosted URL.
    pub fn set_image(self, key: &'static str, url: String) {
        self.edit(|c| *image_slot(c, key) = url.clone());
        if self.user_id().is_none() {
            return self.say("Image applied. Sign in to give it a link Gmail can load");
        }
        spawn_local(async move {
            match self.host(key, url).await {
                Ok(()) => self.say("Image hosted and applied"),
                Err(e) => self.say(format!("Image upload failed: {e}")),
            }
        });
    }

    async fn host(self, key: &'static str, url: String) -> Result<(), String> {
        let user = self.user_id();
        let hosted = supabase::host_image(key, &url).await?;
        // Skip if the image or the user changed while uploading.
        if user.is_some() && user == self.user_id() {
            self.edit(|c| {
                let slot = image_slot(c, key);
                if *slot == url {
                    *slot = hosted;
                }
            });
        }
        Ok(())
    }

    async fn host_embedded(self) -> Result<(), String> {
        for key in ["sign", "photo", "logo"] {
            let mut c = self.cfg.get_untracked();
            let url = image_slot(&mut c, key).clone();
            if url.starts_with("data:") {
                self.host(key, url).await?;
            }
        }
        Ok(())
    }

    async fn save(self) -> Result<(), String> {
        self.host_embedded().await?;
        supabase::save(&self.cfg.get_untracked()).await
    }

    async fn load(self) -> Result<bool, String> {
        let user = self.user_id();
        let found = supabase::load().await?;
        if let Some(c) = found.filter(|_| user == self.user_id()) {
            self.set.set(c);
            return Ok(true);
        }
        Ok(false)
    }

    async fn signed_in(self, s: Session) -> Result<&'static str, String> {
        self.session.set(Some(s));
        if self.cfg.get_untracked() == SignatureConfig::default() {
            let found = self.load().await?;
            return Ok(if found {
                "Loaded your saved signature"
            } else {
                "Signed in"
            });
        }
        self.host_embedded().await?;
        Ok("Signed in. Your draft was kept; use Load for the saved version")
    }

    /// Runs one account action at a time and reports its outcome.
    fn run<F>(self, fut: F)
    where
        F: Future<Output = Result<&'static str, String>> + 'static,
    {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        spawn_local(async move {
            match fut.await {
                Ok("") => {}
                Ok(m) => self.say(m),
                Err(e) => self.say(e),
            }
            self.busy.set(false);
        });
    }
}

#[component]
fn Account() -> impl IntoView {
    let st = expect_context::<Store>();
    let busy = move || st.busy.get();
    let save = move |_| st.run(async move { st.save().await.map(|_| "Saved to your account") });
    let load = move |_| {
        st.run(async move {
            let found = st.load().await?;
            Ok(if found {
                "Loaded your saved signature"
            } else {
                "Nothing saved yet"
            })
        })
    };
    let out = move |_| {
        st.run(async move {
            supabase::sign_out().await;
            st.session.set(None);
            // Shared computers: leave no personal data behind.
            st.set.set(SignatureConfig::default());
            Ok("Signed out; draft cleared from this browser")
        })
    };
    let login = move |_| st.run(async move { supabase::sign_in().await.map(|_| "") });
    view! {
        <div class="flex flex-wrap gap-2 items-center">
            <Show when=move || st.session.with(Option::is_some)
                fallback=move || view! { <button class="btn btn-sm" disabled=busy on:click=login>"Sign in with Google"</button> }>
                <span class="text-sm">{move || st.session.with(|s| s.as_ref().map(|s| s.user.email.clone()))}</span>
                <button class="btn btn-sm" disabled=busy on:click=save>"Save"</button>
                <button class="btn btn-sm" disabled=busy on:click=load>"Load"</button>
                <button class="btn btn-sm btn-ghost" disabled=busy on:click=out>"Sign out"</button>
            </Show>
        </div>
    }
}

type Accessor = fn(&mut SignatureConfig) -> &mut String;

#[component]
fn Field(
    label: &'static str,
    get: Accessor,
    #[prop(default = "text")] kind: &'static str,
) -> impl IntoView {
    let st = expect_context::<Store>();
    let value = move || get(&mut st.cfg.get()).clone();
    let put = move |v: String| st.edit(|c| *get(c) = v);
    view! {
        <label class="block text-sm">
            <span class="font-medium">{label}</span>
            {if kind == "area" {
                view! { <textarea class="textarea w-full" prop:value=value on:input=move |e| put(event_target_value(&e))></textarea> }.into_any()
            } else if kind == "color" {
                view! { <input type="color" class="ml-2 align-middle" prop:value=value on:input=move |e| put(event_target_value(&e)) /> }.into_any()
            } else {
                view! { <input type=kind class="input w-full" prop:value=value on:input=move |e| put(event_target_value(&e)) /> }.into_any()
            }}
        </label>
    }
}

#[component]
fn Choice(
    label: &'static str,
    get: Accessor,
    options: &'static [(&'static str, &'static str)],
) -> impl IntoView {
    let st = expect_context::<Store>();
    view! {
        <label class="block text-sm">
            <span class="font-medium">{label}</span>
            <select class="select w-full" on:change=move |e| st.edit(|c| *get(c) = event_target_value(&e))>
                {options.iter().map(|(v, t)| view! {
                    <option value=*v prop:selected=move || get(&mut st.cfg.get()) == v>{*t}</option>
                }).collect_view()}
            </select>
        </label>
    }
}

#[component]
fn Templates() -> impl IntoView {
    let st = expect_context::<Store>();
    let index = Memo::new(move |_| st.cfg.with(|c| c.preset_index()));
    let mut groups: Vec<(&str, Vec<&Preset>)> = vec![];
    for p in PRESETS {
        match groups.last_mut() {
            Some((g, v)) if *g == p.group => v.push(p),
            _ => groups.push((p.group, vec![p])),
        }
    }
    let pick = move |e| {
        let id = event_target_value(&e);
        if let Some(p) = PRESETS.iter().find(|p| p.id == id) {
            st.edit(|c| c.apply_preset(p));
        }
    };
    view! {
        <select class="select w-full" aria-label="Template" on:change=pick>
            {groups.into_iter().map(|(g, v)| view! {
                <optgroup label=g>
                    {v.into_iter().map(|p| view! {
                        <option value=p.id prop:selected=move || PRESETS[index.get()].id == p.id>{p.name}</option>
                    }).collect_view()}
                </optgroup>
            }).collect_view()}
        </select>
        <div class="flex items-center justify-between gap-2">
            <button class="btn btn-sm" on:click=move |_| st.edit(|c| c.step_preset(-1))>"Previous"</button>
            <span class="text-xs" id="template-info">
                {move || format!("{} / {} · {}", index.get() + 1, PRESETS.len(), PRESETS[index.get()].layout)}
            </span>
            <button class="btn btn-sm" on:click=move |_| st.edit(|c| c.step_preset(1))>"Next"</button>
        </div>
    }
}

#[component]
fn Group(title: &'static str, children: Children) -> impl IntoView {
    view! {
        <section class="card bg-base-100 p-5 space-y-3">
            <h2 class="font-semibold">{title}</h2>
            {children()}
        </section>
    }
}

const FONTS: &[(&str, &str)] = &[
    ("serif", "Serif (Georgia)"),
    ("sans", "Sans (Tahoma/Arial)"),
    ("modern", "Modern (Segoe/Helvetica)"),
];
const SHAPES: &[(&str, &str)] = &[
    ("square", "Square"),
    ("rounded", "Rounded"),
    ("round", "Circle"),
    ("none", "Hide photo"),
];

#[component]
pub fn App() -> impl IntoView {
    let (cfg, set, _) = use_local_storage::<SignatureConfig, JsonSerdeCodec>("sig-config");
    let st = Store {
        cfg,
        set,
        session: RwSignal::new(supabase::saved_session()),
        toast: RwSignal::new((0, String::new())),
        busy: RwSignal::new(false),
    };
    provide_context(st);
    st.run(async move {
        match supabase::finish_sign_in().await? {
            Some(s) => st.signed_in(s).await,
            None => Ok(""),
        }
    });

    view! {
        <header class="bg-primary text-primary-content">
            <div class="max-w-7xl mx-auto px-4 py-3 flex flex-wrap items-center justify-between gap-3">
                <h1 class="text-xl font-semibold">"Email Signature Generator"</h1>
                <Account />
            </div>
        </header>
        <main class="max-w-7xl mx-auto p-4 grid gap-4 lg:grid-cols-[26rem_minmax(0,1fr)] items-start">
            <div class="space-y-4 order-2 lg:order-1 min-w-0">
                <Group title="Template"><Templates /></Group>
                <Group title="Personal">
                    <Field label="Closing line" get=|c| &mut c.closing />
                    <Field label="Full name" get=|c| &mut c.name />
                    <Field label="Job title" get=|c| &mut c.title />
                    <Field label="Phone" get=|c| &mut c.phone kind="tel" />
                    <Field label="Email" get=|c| &mut c.email kind="email" />
                    <Field label="Website" get=|c| &mut c.website kind="url" />
                    <Field label="Facebook URL" get=|c| &mut c.facebook kind="url" />
                    <Field label="LinkedIn URL" get=|c| &mut c.linkedin kind="url" />
                </Group>
                <Group title="Company">
                    <Field label="Company name (Thai)" get=|c| &mut c.co_th />
                    <Field label="Company name (English)" get=|c| &mut c.co_en />
                    <Field label="Tax ID" get=|c| &mut c.tax_id />
                    <Show when=move || !st.cfg.with(|c| c.tax_id_valid())>
                        <p class="text-sm text-error">"A Thai tax ID has 13 digits"</p>
                    </Show>
                    <Field label="Address" get=|c| &mut c.address kind="area" />
                    <Field label="Company mobile" get=|c| &mut c.co_phone />
                    <Field label="Company email" get=|c| &mut c.co_email kind="email" />
                </Group>
                <Group title="Images">
                    <p class="text-sm">"When you are signed in, images are stored at unlisted but public links so Gmail can show them. This includes your handwritten signature."</p>
                    <SignaturePad />
                    <ImagePicker field="sign" label="Handwritten signature" />
                    <ImagePicker field="photo" label="Profile photo" />
                    <ImagePicker field="logo" label="Company logo" />
                </Group>
                <Group title="Style">
                    <Field label="Accent" get=|c| &mut c.accent kind="color" />
                    <Field label="Secondary" get=|c| &mut c.gold kind="color" />
                    <Choice label="Font" get=|c| &mut c.font options=FONTS />
                    <Choice label="Photo shape" get=|c| &mut c.shape options=SHAPES />
                    <label class="block text-sm">
                        <span class="font-medium">"Photo size (px)"</span>
                        <select class="select w-full" on:change=move |e| st.edit(|c| c.photo_size = event_target_value(&e).parse().unwrap_or(120))>
                            {[90u32, 100, 120, 140].map(|n| view! {
                                <option value=n.to_string() prop:selected=move || st.cfg.with(|c| c.photo_size == n)>{n}</option>
                            }).collect_view()}
                        </select>
                    </label>
                    <Field label="Tagline (optional)" get=|c| &mut c.tagline />
                    <Field label="Button text (optional, links to website)" get=|c| &mut c.cta />
                    <Field label="Disclaimer (optional)" get=|c| &mut c.disclaimer kind="area" />
                </Group>
            </div>
            <div class="space-y-4 order-1 lg:order-2 lg:sticky lg:top-4 min-w-0">
                <LivePreview />
                <Instructions />
            </div>
        </main>
        <div class="toast toast-center z-10" role="status" aria-live="polite">
            <Show when=move || st.toast.with(|t| !t.1.is_empty())>
                <div class="alert alert-info" id="toast">{move || st.toast.get().1}</div>
            </Show>
        </div>
    }
}
