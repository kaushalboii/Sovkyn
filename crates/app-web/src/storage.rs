use app_core::{
    add_days_iso, now_ist_iso, today_ist_date, DailyLog, Expense, FirebaseConfig, FirebaseSession,
    Mood, PaymentMethod, Priority, Recurrence, RoutineEntry, SovkynVault, TodoItem,
    TransactionKind,
};
use uuid::Uuid;
use wasm_bindgen::JsCast;
use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Storage, Url};

const VAULT_KEY: &str = "sovkyn_vault_v1";
const FB_CONFIG_KEY: &str = "sovkyn_firebase_config_v1";
const FB_SESSION_KEY: &str = "sovkyn_firebase_session_v1";
const THEME_KEY: &str = "sovkyn_theme_v1";

fn local_storage() -> Option<Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub fn load_theme() -> String {
    let theme = local_storage()
        .and_then(|s| s.get_item(THEME_KEY).ok().flatten())
        .unwrap_or_else(|| "dark".into());
    apply_theme(&theme);
    theme
}

pub fn apply_theme(theme: &str) {
    if let Some(s) = local_storage() {
        let _ = s.set_item(THEME_KEY, theme);
    }
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        if theme == "light" {
            let _ = el.set_attribute("data-theme", "light");
        } else {
            let _ = el.remove_attribute("data-theme");
        }
    }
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

/// Generates realistic India-first sample data so users can explore charts & flows immediately.
pub fn sample_demo_vault() -> SovkynVault {
    let today = today_ist_date();
    let now = now_ist_iso();
    let d1 = add_days_iso(&today, -1).unwrap_or_else(|| today.clone());
    let d2 = add_days_iso(&today, -2).unwrap_or_else(|| today.clone());
    let d3 = add_days_iso(&today, -3).unwrap_or_else(|| today.clone());
    let d4 = add_days_iso(&today, -4).unwrap_or_else(|| today.clone());
    let tomorrow = add_days_iso(&today, 1).unwrap_or_else(|| today.clone());

    let mut vault = SovkynVault::new_default();
    let expenses_seed = [
        ("Filter Coffee & Idli", 9_500, TransactionKind::Expense, "Food & Tea", PaymentMethod::Upi, &today, "Morning tiffin"),
        ("Metro Smart Card", 20_000, TransactionKind::Expense, "Travel & Fuel", PaymentMethod::Upi, &today, "Commute recharge"),
        ("Fresh Vegetables & Milk", 48_000, TransactionKind::Expense, "Groceries", PaymentMethod::Upi, &d1, "Local market"),
        ("Broadband Fiber Bill", 99_900, TransactionKind::Expense, "Bills & Recharge", PaymentMethod::NetBanking, &d2, "Monthly plan"),
        ("Rust Systems Book", 145_000, TransactionKind::Expense, "Learning", PaymentMethod::DebitCard, &d3, "Technical study"),
        ("Freelance Milestone", 2_500_000, TransactionKind::Income, "Salary / Freelance", PaymentMethod::NetBanking, &d4, "Client payout"),
        ("Lunch Thali", 18_000, TransactionKind::Expense, "Food & Tea", PaymentMethod::Cash, &d4, ""),
    ];
    for (title, paise, kind, cat, pm, dt, note) in expenses_seed {
        vault.expenses.push(Expense {
            id: Uuid::new_v4().to_string(),
            title: title.into(),
            amount_paise: paise,
            kind,
            category: cat.into(),
            payment_method: pm,
            date: dt.clone(),
            note: note.into(),
            created_at: now.clone(),
            updated_at: now.clone(),
        });
    }

    vault.todos = vec![
        TodoItem {
            id: Uuid::new_v4().to_string(),
            title: "Connect Firebase Project & Publish Rules".into(),
            priority: Priority::High,
            due_date: Some(today.clone()),
            completed: false,
            recurrence: Recurrence::None,
            category: "Sovkyn".into(),
            notes: "Settings -> Vault & Cloud".into(),
            created_at: now.clone(),
            updated_at: now.clone(),
        },
        TodoItem {
            id: Uuid::new_v4().to_string(),
            title: "Review Monthly UPI Expenses".into(),
            priority: Priority::Medium,
            due_date: Some(tomorrow),
            completed: false,
            recurrence: Recurrence::Weekly,
            category: "Finance".into(),
            notes: "".into(),
            created_at: now.clone(),
            updated_at: now.clone(),
        },
        TodoItem {
            id: Uuid::new_v4().to_string(),
            title: "30-min Evening Walk".into(),
            priority: Priority::Low,
            due_date: Some(today.clone()),
            completed: true,
            recurrence: Recurrence::Daily,
            category: "Health".into(),
            notes: "".into(),
            created_at: now.clone(),
            updated_at: now.clone(),
        },
    ];

    let templates = vault.settings.routine_templates.clone();
    for (idx, dt) in [&today, &d1, &d2, &d3].into_iter().enumerate() {
        let routines = templates
            .iter()
            .enumerate()
            .map(|(i, name)| RoutineEntry {
                name: name.clone(),
                done: (i + idx) % 2 == 0 || i < 3,
            })
            .collect();
        vault.daily_logs.push(DailyLog {
            date: dt.clone(),
            routines,
            did_today: if idx == 0 {
                "Launched Sovkyn Rust vault and logged daily spending.".into()
            } else {
                "Consistent routine & expense tracking.".into()
            },
            focus_tomorrow: "Keep daily spending under target & finish deep work block.".into(),
            mood: if idx % 2 == 0 { Mood::Great } else { Mood::Steady },
            updated_at: now.clone(),
        });
    }
    vault
}
