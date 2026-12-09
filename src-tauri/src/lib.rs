use serde::Serialize;

#[derive(Serialize)]
struct VaultRuntimeInfo {
    app_name: &'static str,
    ist_date: String,
    schema_version: u32,
}

#[tauri::command]
fn sovkyn_runtime_info() -> VaultRuntimeInfo {
    VaultRuntimeInfo {
        app_name: "Sovkyn",
        ist_date: app_core::today_ist_date(),
        schema_version: app_core::SovkynVault::CURRENT_SCHEMA_VERSION,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![sovkyn_runtime_info])
        .run(tauri::generate_context!())
        .expect("error while running Sovkyn Tauri application");
}
