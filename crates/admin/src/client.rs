//! Browser side of the admin API: the token (this tab only unless remembered) and authenticated GETs.

use serde::de::DeserializeOwned;

const KEY: &str = "brass-heavens/admin-token";

fn session() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

fn local() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub fn get_token() -> Option<String> {
    session()
        .and_then(|s| s.get_item(KEY).ok()?)
        .or_else(|| local().and_then(|s| s.get_item(KEY).ok()?))
}

/// Kept for this tab only, unless the owner asks to be remembered on this device.
pub fn set_token(token: &str, remember: bool) {
    clear_token();
    if let Some(s) = if remember { local() } else { session() } {
        let _ = s.set_item(KEY, token);
    }
}

pub fn clear_token() {
    for s in [session(), local()].into_iter().flatten() {
        let _ = s.remove_item(KEY);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ApiError {
    Unauthorized,
    Other(String),
}

async fn call(method: &str, path: &str) -> Result<gloo_net::http::Response, ApiError> {
    let url = format!("/api/admin/{path}");
    let auth = format!("Bearer {}", get_token().unwrap_or_default());
    let req = match method {
        "DELETE" => gloo_net::http::Request::delete(&url),
        _ => gloo_net::http::Request::get(&url),
    };
    let r = req
        .header("authorization", &auth)
        .cache(web_sys::RequestCache::NoStore)
        .send()
        .await
        .map_err(|e| ApiError::Other(format!("Could not reach the server: {e}")))?;
    if r.status() == 401 {
        return Err(ApiError::Unauthorized);
    }
    if !r.ok() {
        return Err(ApiError::Other(format!(
            "The server answered {} for {path}.",
            r.status()
        )));
    }
    Ok(r)
}

pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, ApiError> {
    call("GET", path)
        .await?
        .json::<T>()
        .await
        .map_err(|e| ApiError::Other(format!("Could not read {path}: {e}")))
}

pub async fn delete(path: &str) -> Result<(), ApiError> {
    call("DELETE", path).await.map(|_| ())
}
