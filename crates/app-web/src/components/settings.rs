use app_core::{
    export_expenses_csv, export_todos_csv, export_vault_json, import_vault_json,
    parse_amount_to_paise, FirebaseClient, FirebaseConfig,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{FileReader, HtmlInputElement};

use crate::app::SovkynState;
use crate::storage;

#[component]
pub fn SettingsView(state: SovkynState) -> impl IntoView {
    let init_settings = state.vault.get_untracked().settings;
    let display_name = RwSignal::new(init_settings.display_name);
    let currency_symbol = RwSignal::new(init_settings.currency_symbol);
    let monthly_budget = RwSignal::new(format!("{:.2}", init_settings.monthly_budget_paise as f64 / 100.0));
    let daily_budget = RwSignal::new(format!("{:.2}", init_settings.daily_budget_paise as f64 / 100.0));
    let categories_csv = RwSignal::new(init_settings.expense_categories.join(", "));
    let routines_lines = RwSignal::new(init_settings.routine_templates.join("\n"));

    let init_fb = state.fb_config.get_untracked();
    let fb_project_id = RwSignal::new(init_fb.project_id);
    let fb_api_key = RwSignal::new(init_fb.api_key);
    let auth_email = RwSignal::new(String::new());
    let auth_password = RwSignal::new(String::new());

    let on_save_settings = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let monthly_paise = match parse_amount_to_paise(&monthly_budget.get()) {
            Ok(v) => v,
            Err(e) => {
                state.notify(format!("Monthly budget: {e}"), true);
                return;
            }
        };
        let daily_paise = match parse_amount_to_paise(&daily_budget.get()) {
            Ok(v) => v,
            Err(e) => {
                state.notify(format!("Daily budget: {e}"), true);
                return;
            }
        };

        let cats: Vec<String> = categories_csv
            .get()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let routines: Vec<String> = routines_lines
            .get()
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let mut next = state.vault.get_untracked().settings;
        next.display_name = display_name.get().trim().to_string();
        next.currency_symbol = if currency_symbol.get().trim().is_empty() {
            "₹".into()
        } else {
            currency_symbol.get().trim().to_string()
        };
        next.monthly_budget_paise = monthly_paise;
        next.daily_budget_paise = daily_paise;
        if !cats.is_empty() {
            next.expense_categories = cats;
        }
        next.routine_templates = routines;
        state.save_settings(next);
    };

    let save_fb_config = move |_| {
        let cfg = FirebaseConfig {
            project_id: fb_project_id.get().trim().to_string(),
            api_key: fb_api_key.get().trim().to_string(),
        };
        storage::save_firebase_config(&cfg);
        state.fb_config.set(cfg);
        state.notify("Firebase config saved locally.", false);
    };

    let run_auth = move |is_signup: bool| {
        let cfg = FirebaseConfig {
            project_id: fb_project_id.get().trim().to_string(),
            api_key: fb_api_key.get().trim().to_string(),
        };
        storage::save_firebase_config(&cfg);
        state.fb_config.set(cfg.clone());

        let email = auth_email.get();
        let password = auth_password.get();
        state.syncing.set(true);
        spawn_local(async move {
            let client = FirebaseClient::new(cfg);
            let res = if is_signup {
                client.sign_up(&email, &password).await
            } else {
                client.sign_in(&email, &password).await
            };
            match res {
                Ok(sess) => {
                    storage::save_session(Some(&sess));
                    state.session.set(Some(sess.clone()));
                    if is_signup {
                        let local = state.vault.get_untracked();
                        if let Err(e) = client.push_vault(&sess, &local).await {
                            state.notify(format!("Signed up, push error: {e}"), true);
                        } else {
                            state.notify("Account created & local vault synced to Firebase!", false);
                        }
                    } else {
                        match client.fetch_vault(&sess).await {
                            Ok(cloud_vault) => {
                                if !cloud_vault.expenses.is_empty()
                                    || !cloud_vault.todos.is_empty()
                                    || !cloud_vault.daily_logs.is_empty()
                                {
                                    state.replace_vault(cloud_vault);
                                }
                                state.notify("Signed in & synced with Firebase.", false);
                            }
                            Err(e) => state.notify(format!("Signed in, fetch error: {e}"), true),
                        }
                    }
                    auth_password.set(String::new());
                }
                Err(e) => state.notify(e.to_string(), true),
            }
            state.syncing.set(false);
        });
    };

    let pull_cloud = move |_| {
        let cfg = state.fb_config.get_untracked();
        let Some(sess) = state.session.get_untracked() else {
            return;
        };
        state.syncing.set(true);
        spawn_local(async move {
            let client = FirebaseClient::new(cfg);
            match client.fetch_vault(&sess).await {
                Ok(vault) => {
                    state.replace_vault(vault);
                    state.notify("Pulled latest vault from Firebase.", false);
                }
                Err(e) => state.notify(e.to_string(), true),
            }
            state.syncing.set(false);
        });
    };

    let push_cloud = move |_| {
        let cfg = state.fb_config.get_untracked();
        let Some(sess) = state.session.get_untracked() else {
            return;
        };
        let local = state.vault.get_untracked();
        state.syncing.set(true);
        spawn_local(async move {
            let client = FirebaseClient::new(cfg);
            match client.push_vault(&sess, &local).await {
                Ok(()) => state.notify("Pushed local vault to Firebase.", false),
                Err(e) => state.notify(e.to_string(), true),
            }
            state.syncing.set(false);
        });
    };

    let sign_out = move |_| {
        storage::save_session(None);
        state.session.set(None);
        state.notify("Signed out of Firebase (Local Vault remains intact).", false);
    };

    let on_export_json = move |_| {
        let vault = state.vault.get_untracked();
        match export_vault_json(&vault) {
            Ok(json) => match storage::download_text_file("sovkyn-backup.json", "application/json", &json) {
                Ok(()) => state.notify("Exported sovkyn-backup.json.", false),
                Err(e) => state.notify(e, true),
            },
            Err(e) => state.notify(e.to_string(), true),
        }
    };

    let on_export_expenses_csv = move |_| {
        let vault = state.vault.get_untracked();
        let csv = export_expenses_csv(&vault.expenses);
        match storage::download_text_file("sovkyn-expenses.csv", "text/csv", &csv) {
            Ok(()) => state.notify("Exported sovkyn-expenses.csv.", false),
            Err(e) => state.notify(e, true),
        }
    };

    let on_export_todos_csv = move |_| {
        let vault = state.vault.get_untracked();
        let csv = export_todos_csv(&vault);
        match storage::download_text_file("sovkyn-todos.csv", "text/csv", &csv) {
            Ok(()) => state.notify("Exported sovkyn-todos.csv.", false),
            Err(e) => state.notify(e, true),
        }
    };

    let on_import_json = move |ev: leptos::ev::Event| {
        let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(files) = input.files() else {
            return;
        };
        let Some(file) = files.get(0) else {
            return;
        };
        let Ok(reader) = FileReader::new() else {
            return;
        };
        let reader_clone = reader.clone();
        let onload = Closure::wrap(Box::new(move |_ev: web_sys::ProgressEvent| {
            if let Ok(res) = reader_clone.result() {
                if let Some(text) = res.as_string() {
                    match import_vault_json(&text) {
                        Ok(restored) => {
                            state.replace_vault(restored);
                            state.notify("Backup restored successfully.", false);
                        }
                        Err(e) => state.notify(format!("Invalid backup: {e}"), true),
                    }
                }
            }
        }) as Box<dyn FnMut(_)>);
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        onload.forget();
        let _ = reader.read_as_text(&file);
    };

    view! {
        <div>
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Vault, Budgets & Firebase Cloud"</h1>
                    <p class="page-sub">"Customize budgets & routines, export backups, or sync privately with Firebase"</p>
                </div>
            </div>

            <div class="grid-2" style="margin-bottom: 16px;">
                <div class="card">
                    <h2 class="card-title">"Personal Vault & Budgets"</h2>
                    <form on:submit=on_save_settings>
                        <div class="form-grid">
                            <div class="field">
                                <label>"Vault Name"</label>
                                <input
                                    type="text"
                                    prop:value=move || display_name.get()
                                    on:input=move |ev| display_name.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label>"Currency Symbol"</label>
                                <input
                                    type="text"
                                    prop:value=move || currency_symbol.get()
                                    on:input=move |ev| currency_symbol.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label>"Daily Target Spend"</label>
                                <input
                                    type="number"
                                    step="0.01"
                                    prop:value=move || daily_budget.get()
                                    on:input=move |ev| daily_budget.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label>"Monthly Budget"</label>
                                <input
                                    type="number"
                                    step="0.01"
                                    prop:value=move || monthly_budget.get()
                                    on:input=move |ev| monthly_budget.set(event_target_value(&ev))
                                />
                            </div>
                        </div>

                        <div class="field" style="margin-top: 12px;">
                            <label>"Expense Categories (comma-separated)"</label>
                            <input
                                type="text"
                                prop:value=move || categories_csv.get()
                                on:input=move |ev| categories_csv.set(event_target_value(&ev))
                            />
                        </div>

                        <div class="field" style="margin-top: 12px;">
                            <label>"Default Daily Routines (one per line)"</label>
                            <textarea
                                prop:value=move || routines_lines.get()
                                on:input=move |ev| routines_lines.set(event_target_value(&ev))
                            ></textarea>
                        </div>

                        <div class="btn-row" style="margin-top: 14px;">
                            <button type="submit" class="btn btn-primary">"Save Settings"</button>
                        </div>
                    </form>
                </div>

                <div class="card">
                    <h2 class="card-title">"Firebase Cloud Sync (UID-Isolated)"</h2>
                    <div class="form-grid" style="margin-bottom: 12px;">
                        <div class="field">
                            <label>"Firebase Project ID"</label>
                            <input
                                type="text"
                                placeholder="my-sovkyn-project"
                                prop:value=move || fb_project_id.get()
                                on:input=move |ev| fb_project_id.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label>"Firebase Web API Key"</label>
                            <input
                                type="text"
                                placeholder="AIzaSy..."
                                prop:value=move || fb_api_key.get()
                                on:input=move |ev| fb_api_key.set(event_target_value(&ev))
                            />
                        </div>
                    </div>
                    <div class="btn-row" style="margin-bottom: 16px;">
                        <button class="btn btn-sm" on:click=save_fb_config>"Save Firebase Keys"</button>
                    </div>

                    <Show
                        when=move || state.session.get().is_some()
                        fallback=move || {
                            view! {
                                <div class="form-grid">
                                    <div class="field">
                                        <label>"Email"</label>
                                        <input
                                            type="email"
                                            placeholder="you@example.com"
                                            prop:value=move || auth_email.get()
                                            on:input=move |ev| auth_email.set(event_target_value(&ev))
                                        />
                                    </div>
                                    <div class="field">
                                        <label>"Password"</label>
                                        <input
                                            type="password"
                                            placeholder="Minimum 6 chars"
                                            prop:value=move || auth_password.get()
                                            on:input=move |ev| auth_password.set(event_target_value(&ev))
                                        />
                                    </div>
                                </div>
                                <div class="btn-row" style="margin-top: 12px;">
                                    <button
                                        class="btn btn-primary"
                                        disabled=move || state.syncing.get()
                                        on:click=move |_| run_auth(false)
                                    >
                                        "Sign In"
                                    </button>
                                    <button
                                        class="btn"
                                        disabled=move || state.syncing.get()
                                        on:click=move |_| run_auth(true)
                                    >
                                        "Create Account"
                                    </button>
                                </div>
                            }
                        }
                    >
                        {move || {
                            let sess = state.session.get().unwrap();
                            view! {
                                <div class="vault-pill" style="margin-bottom: 12px;">
                                    <div class="vault-status">
                                        <span class="dot online"></span>
                                        <span>{format!("Signed in as {}", sess.email)}</span>
                                    </div>
                                    <div class="brand-sub">{format!("UID: {}", sess.uid)}</div>
                                </div>
                                <div class="btn-row">
                                    <button
                                        class="btn btn-primary btn-sm"
                                        disabled=move || state.syncing.get()
                                        on:click=push_cloud
                                    >
                                        "Push Local -> Cloud"
                                    </button>
                                    <button
                                        class="btn btn-sm"
                                        disabled=move || state.syncing.get()
                                        on:click=pull_cloud
                                    >
                                        "Pull Cloud -> Local"
                                    </button>
                                    <button class="btn btn-danger btn-sm" on:click=sign_out>
                                        "Sign Out"
                                    </button>
                                </div>
                            }
                        }}
                    </Show>
                </div>
            </div>

            <div class="card">
                <h2 class="card-title">"Zero Data-Loss Backups (JSON & CSV)"</h2>
                <p class="page-sub" style="margin-bottom: 14px;">
                    "Download a complete portable backup anytime or restore from a previous JSON export."
                </p>
                <div class="btn-row">
                    <button class="btn btn-primary" on:click=on_export_json>
                        "Export Full Vault (JSON)"
                    </button>
                    <button class="btn" on:click=on_export_expenses_csv>
                        "Export Expenses (CSV)"
                    </button>
                    <button class="btn" on:click=on_export_todos_csv>
                        "Export To-Dos (CSV)"
                    </button>
                    <label class="btn" style="display: inline-block;">
                        "Restore JSON Backup"
                        <input
                            type="file"
                            accept=".json,application/json"
                            style="display: none;"
                            on:change=on_import_json
                        />
                    </label>
                    <button
                        class="btn"
                        on:click=move |_| {
                            state.replace_vault(storage::sample_demo_vault());
                            state.notify("Sample demo data loaded.", false);
                        }
                    >
                        "Load Demo Data"
                    </button>
                </div>
            </div>
        </div>
    }
}
