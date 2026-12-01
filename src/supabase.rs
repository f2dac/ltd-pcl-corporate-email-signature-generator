//! Minimal Supabase client: Google sign-in (PKCE), one row per user, image hosting.
//! The publishable key is public by design; row-level security protects the data.
use email_sig_gen::{models::SignatureConfig, pkce};
use gloo_net::http::{Request, RequestBuilder, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;
use wasm_bindgen::JsValue;

const URL: &str = match option_env!("SUPABASE_URL") {
    Some(v) => v,
    None => "https://hedpvqtvuwfsfbgnvhpf.supabase.co",
};
const KEY: &str = match option_env!("SUPABASE_PUBLISHABLE_KEY") {
    Some(v) => v,
    None => "sb_publishable_8ALYc7tGUtZ9Oc42sx_Fpg_Y7spI6n1",
};
const SESSION: &str = "sig-session";
const VERIFIER: &str = "sig-pkce-verifier";
const BUCKET: &str = "signature-images";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    #[serde(default)]
    pub email: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    access_token: String,
    refresh_token: String,
    expires_in: f64,
    #[serde(default)]
    expires_at_ms: f64,
    pub user: User,
}

fn win() -> web_sys::Window {
    web_sys::window().expect("window")
}

fn store() -> Option<web_sys::Storage> {
    win().local_storage().ok().flatten()
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub fn saved_session() -> Option<Session> {
    serde_json::from_str(&store()?.get_item(SESSION).ok()??).ok()
}

fn keep_session(s: Option<&Session>) {
    let Some(st) = store() else { return };
    let _ = match s.and_then(|s| serde_json::to_string(s).ok()) {
        Some(j) => st.set_item(SESSION, &j),
        None => st.remove_item(SESSION),
    };
}

/// This page without query or fragment: where Google sends the user back to.
fn page_url() -> String {
    let l = win().location();
    l.origin().unwrap_or_default() + &l.pathname().unwrap_or_default()
}

fn req(b: RequestBuilder) -> RequestBuilder {
    b.header("apikey", KEY)
}

fn authed(b: RequestBuilder, s: &Session) -> RequestBuilder {
    req(b).header("Authorization", &format!("Bearer {}", s.access_token))
}

async fn check(r: Response) -> Result<Response, String> {
    if r.ok() {
        return Ok(r);
    }
    let status = r.status();
    let body: serde_json::Value = r.json().await.unwrap_or_default();
    let msg = ["msg", "message", "error_description", "error"]
        .iter()
        .find_map(|k| body[k].as_str())
        .unwrap_or("request failed")
        .to_string();
    Err(format!("{msg} ({status})"))
}

/// Whether the Google provider is switched on in this Supabase project.
async fn google_enabled() -> Result<bool, String> {
    let r = req(Request::get(&format!("{URL}/auth/v1/settings")));
    let r = check(r.send().await.map_err(err)?).await?;
    let v: serde_json::Value = r.json().await.map_err(err)?;
    Ok(v["external"]["google"] == true)
}

pub async fn sign_in() -> Result<(), String> {
    if !google_enabled().await? {
        return Err("Google sign-in is not enabled in Supabase yet (see README)".into());
    }
    let mut random = [0u8; 32];
    win()
        .crypto()
        .and_then(|c| c.get_random_values_with_u8_array(&mut random).map(|_| ()))
        .map_err(|_| "No secure random source".to_string())?;
    let verifier = pkce::verifier(&random);
    store()
        .and_then(|s| s.set_item(VERIFIER, &verifier).ok())
        .ok_or("Browser storage is blocked")?;
    let to = js_sys::encode_uri_component(&page_url());
    let ch = pkce::challenge(&verifier);
    win()
        .location()
        .assign(&format!(
            "{URL}/auth/v1/authorize?provider=google&redirect_to={to}&code_challenge={ch}&code_challenge_method=s256"
        ))
        .map_err(|_| "Could not open Google sign-in".into())
}

async fn token(grant: &str, body: serde_json::Value) -> Result<Session, String> {
    let url = format!("{URL}/auth/v1/token?grant_type={grant}");
    let r = req(Request::post(&url)).json(&body).map_err(err)?;
    let r = check(r.send().await.map_err(err)?).await?;
    let mut s: Session = r.json().await.map_err(err)?;
    s.expires_at_ms = js_sys::Date::now() + s.expires_in * 1000.0;
    keep_session(Some(&s));
    Ok(s)
}

/// Completes a sign-in redirect, if this page load is one.
pub async fn finish_sign_in() -> Result<Option<Session>, String> {
    let search = win().location().search().unwrap_or_default();
    let Ok(q) = web_sys::UrlSearchParams::new_with_str(&search) else {
        return Ok(None);
    };
    let (code, error) = (q.get("code"), q.get("error_description"));
    if code.is_none() && error.is_none() {
        return Ok(None);
    }
    if let Ok(h) = win().history() {
        let _ = h.replace_state_with_url(&JsValue::NULL, "", Some(&page_url()));
    }
    let verifier = store().and_then(|s| s.get_item(VERIFIER).ok().flatten());
    if let Some(s) = store() {
        let _ = s.remove_item(VERIFIER);
    }
    match (code, verifier) {
        (Some(code), Some(v)) => token("pkce", json!({"auth_code": code, "code_verifier": v}))
            .await
            .map(Some),
        (None, _) => Err(format!("Sign-in failed: {}", error.unwrap_or_default())),
        _ => Err("Sign-in was not started in this browser".into()),
    }
}

/// A session whose access token is good for at least another minute.
async fn fresh() -> Result<Session, String> {
    let s = saved_session().ok_or("Please sign in")?;
    if s.expires_at_ms - js_sys::Date::now() > 60_000.0 {
        return Ok(s);
    }
    let body = json!({"refresh_token": s.refresh_token});
    token("refresh_token", body).await
}

pub async fn sign_out() {
    if let Ok(s) = fresh().await {
        let url = format!("{URL}/auth/v1/logout?scope=local");
        let _ = authed(Request::post(&url), &s).send().await;
    }
    keep_session(None);
}

pub async fn load() -> Result<Option<SignatureConfig>, String> {
    #[derive(Deserialize)]
    struct Row {
        config: SignatureConfig,
    }
    let s = fresh().await?;
    let url = format!("{URL}/rest/v1/signatures?select=config");
    let r = authed(Request::get(&url), &s).send().await.map_err(err)?;
    let rows: Vec<Row> = check(r).await?.json().await.map_err(err)?;
    Ok(rows.into_iter().next().map(|r| r.config))
}

pub async fn save(cfg: &SignatureConfig) -> Result<(), String> {
    let s = fresh().await?;
    let now = js_sys::Date::new_0().to_iso_string().as_string();
    let url = format!("{URL}/rest/v1/signatures?on_conflict=user_id");
    let r = authed(Request::post(&url), &s)
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .json(&json!({"user_id": s.user.id, "config": cfg, "updated_at": now}))
        .map_err(err)?;
    check(r.send().await.map_err(err)?).await.map(|_| ())
}

/// Uploads a `data:` image to the user's folder and returns its public URL.
pub async fn host_image(key: &str, data_url: &str) -> Result<String, String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let (head, body) = data_url.split_once(";base64,").ok_or("Not an image")?;
    let mime = head.strip_prefix("data:").ok_or("Not an image")?;
    let ext = match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        _ => return Err("Only PNG or JPEG can be uploaded".into()),
    };
    let bytes = STANDARD.decode(body).map_err(err)?;
    let s = fresh().await?;
    let id = win()
        .crypto()
        .map_err(|_| "No secure random source")?
        .random_uuid();
    let path = format!("{BUCKET}/{}/{key}-{id}.{ext}", s.user.id);
    let r = authed(
        Request::post(&format!("{URL}/storage/v1/object/{path}")),
        &s,
    )
    .header("Content-Type", mime)
    .header("Cache-Control", "max-age=31536000")
    .body(js_sys::Uint8Array::from(bytes.as_slice()))
    .map_err(err)?;
    check(r.send().await.map_err(err)?).await?;
    Ok(format!("{URL}/storage/v1/object/public/{path}"))
}
