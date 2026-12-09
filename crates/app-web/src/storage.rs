use app_core::{FirebaseConfig, FirebaseSession, SovkynVault};
use wasm_bindgen::JsCast;
use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Storage, Url};

const VAULT_KEY: &str = "sovkyn_vault_v1";
const FB_CONFIG_KEY: &str = "sovkyn_firebase_config_v1";
const FB_SESSION_KEY: &str = "sovkyn_firebase_session_v1";

fn local_storage() -> Option<Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub fn load_vault() -> SovkynVault {
    let Some(storage) = local_storage() else {
        return SovkynVault::new_default();
    };
    let Ok(Some(raw)) = storage.get_item(VAULT_KEY) else {
        return SovkynVault::new_default();
    };
    serde_json::from_str(&raw).unwrap_or_else(|_| SovkynVault::new_default())
}

pub fn save_vault(vault: &SovkynVault) {
    if let (Some(storage), Ok(raw)) = (local_storage(), serde_json::to_string(vault)) {
        let _ = storage.set_item(VAULT_KEY, &raw);
    }
}

pub fn load_firebase_config() -> FirebaseConfig {
    if let Some(storage) = local_storage() {
        if let Ok(Some(raw)) = storage.get_item(FB_CONFIG_KEY) {
            if let Ok(cfg) = serde_json::from_str::<FirebaseConfig>(&raw) {
                if cfg.is_configured() {
                    return cfg;
                }
            }
        }
    }
    FirebaseConfig {
        api_key: option_env!("SOVKYN_FIREBASE_API_KEY")
            .unwrap_or("")
            .to_string(),
        project_id: option_env!("SOVKYN_FIREBASE_PROJECT_ID")
            .unwrap_or("")
            .to_string(),
    }
}

pub fn save_firebase_config(cfg: &FirebaseConfig) {
    if let (Some(storage), Ok(raw)) = (local_storage(), serde_json::to_string(cfg)) {
        let _ = storage.set_item(FB_CONFIG_KEY, &raw);
    }
}

pub fn load_session() -> Option<FirebaseSession> {
    let storage = local_storage()?;
    let raw = storage.get_item(FB_SESSION_KEY).ok().flatten()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_session(session: Option<&FirebaseSession>) {
    let Some(storage) = local_storage() else {
        return;
    };
    match session {
        Some(s) => {
            if let Ok(raw) = serde_json::to_string(s) {
                let _ = storage.set_item(FB_SESSION_KEY, &raw);
            }
        }
        None => {
            let _ = storage.remove_item(FB_SESSION_KEY);
        }
    }
}

/// Triggers a browser file download for JSON/CSV backups.
pub fn download_text_file(filename: &str, mime_type: &str, content: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("No browser window")?;
    let document = window.document().ok_or("No document")?;

    let parts = js_sys::Array::new();
    parts.push(&wasm_bindgen::JsValue::from_str(content));

    let bag = BlobPropertyBag::new();
    bag.set_type(mime_type);

    let blob = Blob::new_with_str_sequence_and_options(&parts, &bag)
        .map_err(|_| "Failed to create download blob")?;
    let url = Url::create_object_url_with_blob(&blob)
        .map_err(|_| "Failed to create object URL")?;

    let anchor: HtmlAnchorElement = document
        .create_element("a")
        .map_err(|_| "Failed to create anchor")?
        .dyn_into()
        .map_err(|_| "Anchor cast failed")?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor.click();

    let _ = Url::revoke_object_url(&url);
    Ok(())
}
