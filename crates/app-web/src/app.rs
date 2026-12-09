use app_core::{
    next_recurrence_date, now_ist_iso, today_ist_date, CoreError, DailyLog, Expense,
    FirebaseClient, FirebaseConfig, FirebaseSession, SovkynVault, TodoItem, UserSettings,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use uuid::Uuid;

use crate::components::ui::nav_icon;
use crate::components::{DailyLifeView, ExpensesView, SettingsView, TodayHubView, TodosView};
use crate::storage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Today,
    Expenses,
    Todos,
    DailyLife,
    Settings,
}

/// Shared reactive state passed to all Sovkyn views.
#[derive(Clone, Copy)]
pub struct SovkynState {
    pub vault: RwSignal<SovkynVault>,
    pub fb_config: RwSignal<FirebaseConfig>,
    pub session: RwSignal<Option<FirebaseSession>>,
    pub syncing: RwSignal<bool>,
    pub toast: RwSignal<Option<(String, bool)>>,
    pub active_tab: RwSignal<ActiveTab>,
    pub theme: RwSignal<String>,
}

impl SovkynState {
    pub fn new() -> Self {
        Self {
            vault: RwSignal::new(storage::load_vault()),
            fb_config: RwSignal::new(storage::load_firebase_config()),
            session: RwSignal::new(storage::load_session()),
            syncing: RwSignal::new(false),
            toast: RwSignal::new(None),
            active_tab: RwSignal::new(ActiveTab::Today),
            theme: RwSignal::new(storage::load_theme()),
        }
    }

    pub fn toggle_theme(&self) {
        let next = if self.theme.get_untracked() == "light" {
            "dark".to_string()
        } else {
            "light".to_string()
        };
        storage::apply_theme(&next);
        self.theme.set(next);
    }

    pub fn notify(&self, message: impl Into<String>, is_error: bool) {
        self.toast.set(Some((message.into(), is_error)));
    }

    fn persist_local(&self) {
        self.vault.with_untracked(storage::save_vault);
    }

    pub fn add_expense(&self, mut expense: Expense) -> Result<(), CoreError> {
        if expense.id.is_empty() {
            expense.id = Uuid::new_v4().to_string();
        }
        let now = now_ist_iso();
        if expense.created_at.is_empty() {
            expense.created_at = now.clone();
        }
        expense.updated_at = now;
        expense.validate()?;

        let for_cloud = expense.clone();
        self.vault.update(|v| {
            if let Some(existing) = v.expenses.iter_mut().find(|e| e.id == expense.id) {
                *existing = expense;
            } else {
                v.expenses.insert(0, expense);
            }
        });
        self.persist_local();
        self.notify("Expense saved.", false);

        self.spawn_cloud_op(move |client, sess| async move {
            client.upsert_expense(&sess, &for_cloud).await
        });
        Ok(())
    }

    pub fn delete_expense(&self, id: String) {
        self.vault.update(|v| {
            v.expenses.retain(|e| e.id != id);
        });
        self.persist_local();
        self.notify("Entry deleted.", false);

        self.spawn_cloud_op(move |client, sess| async move {
            client.delete_expense(&sess, &id).await
        });
    }

    pub fn add_todo(&self, mut todo: TodoItem) -> Result<(), CoreError> {
        if todo.id.is_empty() {
            todo.id = Uuid::new_v4().to_string();
        }
        let now = now_ist_iso();
        if todo.created_at.is_empty() {
            todo.created_at = now.clone();
        }
        todo.updated_at = now;
        todo.validate()?;

        let for_cloud = todo.clone();
        self.vault.update(|v| {
            if let Some(existing) = v.todos.iter_mut().find(|t| t.id == todo.id) {
                *existing = todo;
            } else {
                v.todos.insert(0, todo);
            }
        });
        self.persist_local();
        self.notify("To-Do saved.", false);

        self.spawn_cloud_op(move |client, sess| async move {
            client.upsert_todo(&sess, &for_cloud).await
        });
        Ok(())
    }

    pub fn toggle_todo(&self, id: String) {
        let today = today_ist_date();
        let now = now_ist_iso();
        let mut updated_todo: Option<TodoItem> = None;
        let mut next_recurring: Option<TodoItem> = None;

        self.vault.update(|v| {
            if let Some(todo) = v.todos.iter_mut().find(|t| t.id == id) {
                todo.completed = !todo.completed;
                todo.updated_at = now.clone();
                updated_todo = Some(todo.clone());

                if todo.completed {
                    if let Some(next_due) =
                        next_recurrence_date(todo.due_date.as_deref(), todo.recurrence, &today)
                    {
                        next_recurring = Some(TodoItem {
                            id: Uuid::new_v4().to_string(),
                            title: todo.title.clone(),
                            priority: todo.priority,
                            due_date: Some(next_due),
                            completed: false,
                            recurrence: todo.recurrence,
                            category: todo.category.clone(),
                            notes: todo.notes.clone(),
                            created_at: now.clone(),
                            updated_at: now.clone(),
                        });
                    }
                }
            }
            if let Some(ref next_item) = next_recurring {
                v.todos.insert(0, next_item.clone());
            }
        });
        self.persist_local();

        if let Some(item) = updated_todo {
            self.spawn_cloud_op(move |client, sess| async move {
                client.upsert_todo(&sess, &item).await?;
                if let Some(next_item) = next_recurring {
                    client.upsert_todo(&sess, &next_item).await?;
                }
                Ok(())
            });
        }
    }

    pub fn delete_todo(&self, id: String) {
        self.vault.update(|v| {
            v.todos.retain(|t| t.id != id);
        });
        self.persist_local();
        self.notify("To-Do deleted.", false);

        self.spawn_cloud_op(move |client, sess| async move {
            client.delete_todo(&sess, &id).await
        });
    }

    pub fn upsert_daily_log(&self, mut log: DailyLog) {
        log.updated_at = now_ist_iso();
        let for_cloud = log.clone();
        self.vault.update(|v| {
            if let Some(existing) = v.daily_logs.iter_mut().find(|l| l.date == log.date) {
                *existing = log;
            } else {
                v.daily_logs.insert(0, log);
            }
        });
        self.persist_local();

        self.spawn_cloud_op(move |client, sess| async move {
            client.upsert_daily_log(&sess, &for_cloud).await
        });
    }

    pub fn save_settings(&self, mut settings: UserSettings) {
        settings.updated_at = now_ist_iso();
        let for_cloud = settings.clone();
        self.vault.update(|v| {
            v.settings = settings;
        });
        self.persist_local();
        self.notify("Settings updated.", false);

        self.spawn_cloud_op(move |client, sess| async move {
            client.upsert_settings(&sess, &for_cloud).await
        });
    }

    pub fn replace_vault(&self, new_vault: SovkynVault) {
        self.vault.set(new_vault);
        self.persist_local();
    }

    fn spawn_cloud_op<F, Fut>(&self, op: F)
    where
        F: FnOnce(FirebaseClient, FirebaseSession) -> Fut + 'static,
        Fut: std::future::Future<Output = Result<(), CoreError>> + 'static,
    {
        let cfg = self.fb_config.get_untracked();
        let Some(sess) = self.session.get_untracked() else {
            return;
        };
        if !cfg.is_configured() {
            return;
        }
        let state = *self;
        spawn_local(async move {
            let client = FirebaseClient::new(cfg);
            if let Err(err) = op(client.clone(), sess.clone()).await {
                if let CoreError::Firestore { status: 401, .. } = err {
                    if let Ok(refreshed) = client.refresh_session(&sess).await {
                        storage::save_session(Some(&refreshed));
                        state.session.set(Some(refreshed));
                    }
                }
                state.notify(format!("Cloud sync note: {err}"), true);
            }
        });
    }
}

#[component]
pub fn App() -> impl IntoView {
    let state = SovkynState::new();
    let active_tab = state.active_tab;

    let nav_items = [
        (ActiveTab::Today, "Today Hub", "Today", "hub"),
        (ActiveTab::Expenses, "Expenses", "Spend", "wallet"),
        (ActiveTab::Todos, "To-Dos", "Tasks", "tasks"),
        (ActiveTab::DailyLife, "Daily Life", "Life", "life"),
        (ActiveTab::Settings, "Vault & Cloud", "Vault", "vault"),
    ];

    view! {
        <div>
            <header class="mobile-topbar">
                <div class="brand">
                    <div class="brand-mark" style="width: 32px; height: 32px; font-size: 0.95rem;">"S"</div>
                    <div>
                        <div class="brand-title" style="font-size: 1rem;">"Sovkyn"</div>
                    </div>
                </div>
                <div class="btn-row">
                    <span class="badge accent">
                        {move || if state.session.get().is_some() { "Cloud" } else { "Local" }}
                    </span>
                    <button
                        class="icon-btn"
                        title="Toggle Light / Dark theme"
                        on:click=move |_| state.toggle_theme()
                    >
                        {nav_icon("sun")}
                    </button>
                </div>
            </header>

            <div class="app-shell">
                <aside class="sidebar">
                    <div class="brand-row">
                        <div class="brand">
                            <div class="brand-mark">"S"</div>
                            <div>
                                <div class="brand-title">"Sovkyn"</div>
                                <div class="brand-sub">"Personal Rust Vault"</div>
                            </div>
                        </div>
                        <button
                            class="icon-btn"
                            title="Toggle Light / Dark theme"
                            on:click=move |_| state.toggle_theme()
                        >
                            {nav_icon("sun")}
                        </button>
                    </div>

                    <nav class="nav-list">
                        {nav_items
                            .into_iter()
                            .map(|(tab, label, _, icon_name)| {
                                view! {
                                    <button
                                        class=move || {
                                            if active_tab.get() == tab {
                                                "nav-btn active"
                                            } else {
                                                "nav-btn"
                                            }
                                        }
                                        on:click=move |_| active_tab.set(tab)
                                    >
                                        <span class="nav-btn-left">
                                            {nav_icon(icon_name)}
                                            <span>{label}</span>
                                        </span>
                                        {(tab == ActiveTab::Todos).then(|| {
                                            view! {
                                                <span class="nav-pill-count">
                                                    {move || state.vault.get().todos.iter().filter(|t| !t.completed).count()}
                                                </span>
                                            }
                                        })}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </nav>

                    <div class="vault-pill">
                        <div class="vault-status">
                            <span class=move || {
                                if state.session.get().is_some() {
                                    "dot online"
                                } else {
                                    "dot"
                                }
                            }></span>
                            <span>
                                {move || {
                                    if state.session.get().is_some() {
                                        "Firebase Synced"
                                    } else {
                                        "Local Vault Mode"
                                    }
                                }}
                            </span>
                        </div>
                        <div class="brand-sub">
                            {move || {
                                state
                                    .session
                                    .get()
                                    .map(|s| s.email)
                                    .unwrap_or_else(|| "Offline-ready · IST UTC+05:30".into())
                            }}
                        </div>
                    </div>
                </aside>

                <main class="main-area">
                    {move || match active_tab.get() {
                        ActiveTab::Today => view! { <TodayHubView state=state /> }.into_any(),
                        ActiveTab::Expenses => view! { <ExpensesView state=state /> }.into_any(),
                        ActiveTab::Todos => view! { <TodosView state=state /> }.into_any(),
                        ActiveTab::DailyLife => view! { <DailyLifeView state=state /> }.into_any(),
                        ActiveTab::Settings => view! { <SettingsView state=state /> }.into_any(),
                    }}
                </main>
            </div>

            <nav class="mobile-nav">
                {nav_items
                    .into_iter()
                    .map(|(tab, _, short, icon_name)| {
                        view! {
                            <button
                                class=move || if active_tab.get() == tab { "active" } else { "" }
                                on:click=move |_| active_tab.set(tab)
                            >
                                {nav_icon(icon_name)}
                                <span>{short}</span>
                            </button>
                        }
                    })
                    .collect_view()}
            </nav>

            <Show when=move || state.toast.get().is_some()>
                {move || {
                    let (msg, is_err) = state.toast.get().unwrap_or_default();
                    let cls = if is_err { "toast error" } else { "toast" };
                    view! {
                        <div class=cls on:click=move |_| state.toast.set(None)>
                            {msg}
                        </div>
                    }
                }}
            </Show>
        </div>
    }
}
