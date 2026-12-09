use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::models::{
    CoreError, DailyLog, Expense, Mood, PaymentMethod, Priority, Recurrence, RoutineEntry,
    SovkynVault, TodoItem, TransactionKind, UserSettings,
};

/// Firebase Web API configuration provided via `.env` at build time or Settings UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FirebaseConfig {
    pub api_key: String,
    pub project_id: String,
}

impl FirebaseConfig {
    pub fn is_configured(&self) -> bool {
        !self.api_key.trim().is_empty() && !self.project_id.trim().is_empty()
    }
}

/// Authenticated Firebase user session tokens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirebaseSession {
    pub uid: String,
    pub email: String,
    pub id_token: String,
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthResponse {
    local_id: String,
    email: String,
    id_token: String,
    refresh_token: String,
}

#[derive(Debug, Deserialize)]
struct RefreshResponse {
    user_id: String,
    id_token: String,
    refresh_token: String,
}

#[derive(Debug, Deserialize)]
struct FirebaseErrorEnvelope {
    error: FirebaseErrorBody,
}

#[derive(Debug, Deserialize)]
struct FirebaseErrorBody {
    message: Option<String>,
}

/// Pure-Rust Firebase Auth + Cloud Firestore REST client (works in WASM and native).
#[derive(Debug, Clone)]
pub struct FirebaseClient {
    http: reqwest::Client,
    config: FirebaseConfig,
}

impl FirebaseClient {
    pub fn new(config: FirebaseConfig) -> Self {
        Self {
            http: reqwest::Client::new(),
            config,
        }
    }

    fn require_config(&self) -> Result<(), CoreError> {
        if !self.config.is_configured() {
            return Err(CoreError::Validation(
                "Firebase Project ID and Web API Key must be configured first.".into(),
            ));
        }
        Ok(())
    }

    fn doc_base(&self, uid: &str) -> String {
        format!(
            "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents/users/{}",
            self.config.project_id.trim(),
            uid
        )
    }

    /// Registers a new user with Email + Password in Firebase Authentication.
    pub async fn sign_up(&self, email: &str, password: &str) -> Result<FirebaseSession, CoreError> {
        self.auth_request("accounts:signUp", email, password).await
    }

    /// Signs in an existing user with Email + Password in Firebase Authentication.
    pub async fn sign_in(&self, email: &str, password: &str) -> Result<FirebaseSession, CoreError> {
        self.auth_request("accounts:signInWithPassword", email, password)
            .await
    }

    async fn auth_request(
        &self,
        endpoint: &str,
        email: &str,
        password: &str,
    ) -> Result<FirebaseSession, CoreError> {
        self.require_config()?;
        let url = format!(
            "https://identitytoolkit.googleapis.com/v1/{endpoint}?key={}",
            self.config.api_key.trim()
        );
        let resp = self
            .http
            .post(url)
            .json(&json!({
                "email": email.trim(),
                "password": password,
                "returnSecureToken": true
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(e.to_string()))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| CoreError::Network(e.to_string()))?;

        if !status.is_success() {
            let msg = serde_json::from_str::<FirebaseErrorEnvelope>(&text)
                .ok()
                .and_then(|e| e.error.message)
                .unwrap_or(text);
            return Err(CoreError::FirebaseAuth {
                code: status.as_u16().to_string(),
                message: msg,
            });
        }

        let parsed: AuthResponse = serde_json::from_str(&text)?;
        Ok(FirebaseSession {
            uid: parsed.local_id,
            email: parsed.email,
            id_token: parsed.id_token,
            refresh_token: parsed.refresh_token,
        })
    }

    /// Refreshes an expired Firebase ID token using the stored refresh token.
    pub async fn refresh_session(
        &self,
        session: &FirebaseSession,
    ) -> Result<FirebaseSession, CoreError> {
        self.require_config()?;
        let url = format!(
            "https://securetoken.googleapis.com/v1/token?key={}",
            self.config.api_key.trim()
        );
        let resp = self
            .http
            .post(url)
            .json(&json!({
                "grant_type": "refresh_token",
                "refresh_token": session.refresh_token
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(e.to_string()))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| CoreError::Network(e.to_string()))?;
        if !status.is_success() {
            return Err(CoreError::FirebaseAuth {
                code: status.as_u16().to_string(),
                message: text,
            });
        }
        let parsed: RefreshResponse = serde_json::from_str(&text)?;
        Ok(FirebaseSession {
            uid: parsed.user_id,
            email: session.email.clone(),
            id_token: parsed.id_token,
            refresh_token: parsed.refresh_token,
        })
    }

    /// Pulls all user-owned collections (`expenses`, `todos`, `daily_logs`, `settings`) from Firestore.
    pub async fn fetch_vault(&self, session: &FirebaseSession) -> Result<SovkynVault, CoreError> {
        self.require_config()?;
        let mut vault = SovkynVault::new_default();

        for doc in self.list_collection(session, "expenses").await? {
            if let Some(exp) = expense_from_firestore(&doc) {
                vault.expenses.push(exp);
            }
        }
        for doc in self.list_collection(session, "todos").await? {
            if let Some(todo) = todo_from_firestore(&doc) {
                vault.todos.push(todo);
            }
        }
        for doc in self.list_collection(session, "daily_logs").await? {
            if let Some(log) = daily_log_from_firestore(&doc) {
                vault.daily_logs.push(log);
            }
        }
        if let Some(settings_doc) = self.get_document(session, "settings", "profile").await? {
            vault.settings = settings_from_firestore(&settings_doc);
        }

        Ok(vault)
    }

    /// Upserts an expense document under `users/{uid}/expenses/{id}`.
    pub async fn upsert_expense(
        &self,
        session: &FirebaseSession,
        expense: &Expense,
    ) -> Result<(), CoreError> {
        expense.validate()?;
        let fields = expense_to_firestore(expense);
        self.patch_document(session, "expenses", &expense.id, fields)
            .await
    }

    /// Deletes an expense document from Firestore.
    pub async fn delete_expense(
        &self,
        session: &FirebaseSession,
        expense_id: &str,
    ) -> Result<(), CoreError> {
        self.delete_document(session, "expenses", expense_id).await
    }

    /// Upserts a to-do document under `users/{uid}/todos/{id}`.
    pub async fn upsert_todo(
        &self,
        session: &FirebaseSession,
        todo: &TodoItem,
    ) -> Result<(), CoreError> {
        todo.validate()?;
        let fields = todo_to_firestore(todo);
        self.patch_document(session, "todos", &todo.id, fields)
            .await
    }

    /// Deletes a to-do document from Firestore.
    pub async fn delete_todo(
        &self,
        session: &FirebaseSession,
        todo_id: &str,
    ) -> Result<(), CoreError> {
        self.delete_document(session, "todos", todo_id).await
    }

    /// Upserts a daily life log under `users/{uid}/daily_logs/{YYYY-MM-DD}`.
    pub async fn upsert_daily_log(
        &self,
        session: &FirebaseSession,
        log: &DailyLog,
    ) -> Result<(), CoreError> {
        let fields = daily_log_to_firestore(log);
        self.patch_document(session, "daily_logs", &log.date, fields)
            .await
    }

    /// Upserts user settings under `users/{uid}/settings/profile`.
    pub async fn upsert_settings(
        &self,
        session: &FirebaseSession,
        settings: &UserSettings,
    ) -> Result<(), CoreError> {
        let fields = settings_to_firestore(settings);
        self.patch_document(session, "settings", "profile", fields)
            .await
    }

    /// Pushes every item in a local vault to Firestore (helpful after first sign-in).
    pub async fn push_vault(
        &self,
        session: &FirebaseSession,
        vault: &SovkynVault,
    ) -> Result<(), CoreError> {
        self.upsert_settings(session, &vault.settings).await?;
        for exp in &vault.expenses {
            self.upsert_expense(session, exp).await?;
        }
        for todo in &vault.todos {
            self.upsert_todo(session, todo).await?;
        }
        for log in &vault.daily_logs {
            self.upsert_daily_log(session, log).await?;
        }
        Ok(())
    }

    async fn list_collection(
        &self,
        session: &FirebaseSession,
        collection: &str,
    ) -> Result<Vec<FirestoreDocument>, CoreError> {
        let mut docs = Vec::new();
        let mut page_token: Option<String> = None;
        loop {
            let mut url = format!("{}/{collection}?pageSize=100", self.doc_base(&session.uid));
            if let Some(token) = &page_token {
                url.push_str(&format!("&pageToken={token}"));
            }
            let resp = self
                .http
                .get(url)
                .bearer_auth(&session.id_token)
                .send()
                .await
                .map_err(|e| CoreError::Network(e.to_string()))?;

            let status = resp.status();
            let text = resp
                .text()
                .await
                .map_err(|e| CoreError::Network(e.to_string()))?;

            if status.as_u16() == 404 {
                break;
            }
            if !status.is_success() {
                return Err(parse_firestore_error(status.as_u16(), text));
            }
            let page: ListDocumentsResponse = serde_json::from_str(&text)?;
            docs.extend(page.documents.into_iter());
            match page.next_page_token {
                Some(t) if !t.is_empty() => page_token = Some(t),
                _ => break,
            }
        }
        Ok(docs)
    }

    async fn get_document(
        &self,
        session: &FirebaseSession,
        collection: &str,
        doc_id: &str,
    ) -> Result<Option<FirestoreDocument>, CoreError> {
        let url = format!("{}/{collection}/{doc_id}", self.doc_base(&session.uid));
        let resp = self
            .http
            .get(url)
            .bearer_auth(&session.id_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(e.to_string()))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| CoreError::Network(e.to_string()))?;
        if status.as_u16() == 404 {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(parse_firestore_error(status.as_u16(), text));
        }
        Ok(Some(serde_json::from_str(&text)?))
    }

    async fn patch_document(
        &self,
        session: &FirebaseSession,
        collection: &str,
        doc_id: &str,
        fields: BTreeMap<String, Value>,
    ) -> Result<(), CoreError> {
        let url = format!("{}/{collection}/{doc_id}", self.doc_base(&session.uid));
        let resp = self
            .http
            .patch(url)
            .bearer_auth(&session.id_token)
            .json(&json!({ "fields": fields }))
            .send()
            .await
            .map_err(|e| CoreError::Network(e.to_string()))?;

        let status = resp.status();
        if !status.is_success() {
            let text = resp
                .text()
                .await
                .map_err(|e| CoreError::Network(e.to_string()))?;
            return Err(parse_firestore_error(status.as_u16(), text));
        }
        Ok(())
    }

    async fn delete_document(
        &self,
        session: &FirebaseSession,
        collection: &str,
        doc_id: &str,
    ) -> Result<(), CoreError> {
        let url = format!("{}/{collection}/{doc_id}", self.doc_base(&session.uid));
        let resp = self
            .http
            .delete(url)
            .bearer_auth(&session.id_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(e.to_string()))?;

        let status = resp.status();
        if status.as_u16() == 404 || status.is_success() {
            return Ok(());
        }
        let text = resp
            .text()
            .await
            .map_err(|e| CoreError::Network(e.to_string()))?;
        Err(parse_firestore_error(status.as_u16(), text))
    }
}

fn parse_firestore_error(status: u16, body: String) -> CoreError {
    let message = serde_json::from_str::<FirebaseErrorEnvelope>(&body)
        .ok()
        .and_then(|e| e.error.message)
        .unwrap_or(body);
    CoreError::Firestore { status, message }
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ListDocumentsResponse {
    #[serde(default)]
    documents: Vec<FirestoreDocument>,
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FirestoreDocument {
    name: String,
    #[serde(default)]
    fields: BTreeMap<String, Value>,
}

impl FirestoreDocument {
    fn id(&self) -> String {
        self.name
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_string()
    }
}

fn fs_str(v: &str) -> Value {
    json!({ "stringValue": v })
}

fn fs_int(v: i64) -> Value {
    json!({ "integerValue": v.to_string() })
}

fn fs_bool(v: bool) -> Value {
    json!({ "booleanValue": v })
}

fn fs_str_array(items: &[String]) -> Value {
    let values: Vec<Value> = items.iter().map(|s| fs_str(s)).collect();
    json!({ "arrayValue": { "values": values } })
}

fn read_str(fields: &BTreeMap<String, Value>, key: &str) -> String {
    fields
        .get(key)
        .and_then(|v| v.get("stringValue"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn read_int(fields: &BTreeMap<String, Value>, key: &str) -> i64 {
    fields
        .get(key)
        .and_then(|v| v.get("integerValue"))
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
}

fn read_bool(fields: &BTreeMap<String, Value>, key: &str) -> bool {
    fields
        .get(key)
        .and_then(|v| v.get("booleanValue"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn read_str_array(fields: &BTreeMap<String, Value>, key: &str) -> Vec<String> {
    fields
        .get(key)
        .and_then(|v| v.get("arrayValue"))
        .and_then(|v| v.get("values"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("stringValue").and_then(Value::as_str))
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn expense_to_firestore(exp: &Expense) -> BTreeMap<String, Value> {
    let mut f = BTreeMap::new();
    f.insert("title".into(), fs_str(&exp.title));
    f.insert("amount_paise".into(), fs_int(exp.amount_paise));
    f.insert("kind".into(), fs_str(exp.kind.as_str()));
    f.insert("category".into(), fs_str(&exp.category));
    f.insert(
        "payment_method".into(),
        fs_str(exp.payment_method.as_str()),
    );
    f.insert("date".into(), fs_str(&exp.date));
    f.insert("note".into(), fs_str(&exp.note));
    f.insert("created_at".into(), fs_str(&exp.created_at));
    f.insert("updated_at".into(), fs_str(&exp.updated_at));
    f
}

fn expense_from_firestore(doc: &FirestoreDocument) -> Option<Expense> {
    let title = read_str(&doc.fields, "title");
    if title.is_empty() {
        return None;
    }
    Some(Expense {
        id: doc.id(),
        title,
        amount_paise: read_int(&doc.fields, "amount_paise"),
        kind: TransactionKind::from_str_lossy(&read_str(&doc.fields, "kind")),
        category: read_str(&doc.fields, "category"),
        payment_method: PaymentMethod::from_str_lossy(&read_str(&doc.fields, "payment_method")),
        date: read_str(&doc.fields, "date"),
        note: read_str(&doc.fields, "note"),
        created_at: read_str(&doc.fields, "created_at"),
        updated_at: read_str(&doc.fields, "updated_at"),
    })
}

fn todo_to_firestore(todo: &TodoItem) -> BTreeMap<String, Value> {
    let mut f = BTreeMap::new();
    f.insert("title".into(), fs_str(&todo.title));
    f.insert("priority".into(), fs_str(todo.priority.as_str()));
    f.insert(
        "due_date".into(),
        fs_str(todo.due_date.as_deref().unwrap_or("")),
    );
    f.insert("completed".into(), fs_bool(todo.completed));
    f.insert("recurrence".into(), fs_str(todo.recurrence.as_str()));
    f.insert("category".into(), fs_str(&todo.category));
    f.insert("notes".into(), fs_str(&todo.notes));
    f.insert("created_at".into(), fs_str(&todo.created_at));
    f.insert("updated_at".into(), fs_str(&todo.updated_at));
    f
}

fn todo_from_firestore(doc: &FirestoreDocument) -> Option<TodoItem> {
    let title = read_str(&doc.fields, "title");
    if title.is_empty() {
        return None;
    }
    let due_raw = read_str(&doc.fields, "due_date");
    Some(TodoItem {
        id: doc.id(),
        title,
        priority: Priority::from_str_lossy(&read_str(&doc.fields, "priority")),
        due_date: if due_raw.is_empty() {
            None
        } else {
            Some(due_raw)
        },
        completed: read_bool(&doc.fields, "completed"),
        recurrence: Recurrence::from_str_lossy(&read_str(&doc.fields, "recurrence")),
        category: read_str(&doc.fields, "category"),
        notes: read_str(&doc.fields, "notes"),
        created_at: read_str(&doc.fields, "created_at"),
        updated_at: read_str(&doc.fields, "updated_at"),
    })
}

fn daily_log_to_firestore(log: &DailyLog) -> BTreeMap<String, Value> {
    let mut f = BTreeMap::new();
    let routine_values: Vec<Value> = log
        .routines
        .iter()
        .map(|r| {
            json!({
                "mapValue": {
                    "fields": {
                        "name": fs_str(&r.name),
                        "done": fs_bool(r.done)
                    }
                }
            })
        })
        .collect();
    f.insert(
        "routines".into(),
        json!({ "arrayValue": { "values": routine_values } }),
    );
    f.insert("did_today".into(), fs_str(&log.did_today));
    f.insert("focus_tomorrow".into(), fs_str(&log.focus_tomorrow));
    f.insert("mood".into(), fs_str(log.mood.as_str()));
    f.insert("updated_at".into(), fs_str(&log.updated_at));
    f
}

fn daily_log_from_firestore(doc: &FirestoreDocument) -> Option<DailyLog> {
    let date = doc.id();
    if date.is_empty() {
        return None;
    }
    let routines = doc
        .fields
        .get("routines")
        .and_then(|v| v.get("arrayValue"))
        .and_then(|v| v.get("values"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let fields = item.get("mapValue")?.get("fields")?.as_object()?;
                    let name = fields.get("name")?.get("stringValue")?.as_str()?.to_string();
                    let done = fields
                        .get("done")
                        .and_then(|d| d.get("booleanValue"))
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    Some(RoutineEntry { name, done })
                })
                .collect()
        })
        .unwrap_or_default();

    Some(DailyLog {
        date,
        routines,
        did_today: read_str(&doc.fields, "did_today"),
        focus_tomorrow: read_str(&doc.fields, "focus_tomorrow"),
        mood: Mood::from_str_lossy(&read_str(&doc.fields, "mood")),
        updated_at: read_str(&doc.fields, "updated_at"),
    })
}

fn settings_to_firestore(s: &UserSettings) -> BTreeMap<String, Value> {
    let mut f = BTreeMap::new();
    f.insert("display_name".into(), fs_str(&s.display_name));
    f.insert("currency_symbol".into(), fs_str(&s.currency_symbol));
    f.insert(
        "monthly_budget_paise".into(),
        fs_int(s.monthly_budget_paise),
    );
    f.insert("daily_budget_paise".into(), fs_int(s.daily_budget_paise));
    f.insert(
        "expense_categories".into(),
        fs_str_array(&s.expense_categories),
    );
    f.insert(
        "routine_templates".into(),
        fs_str_array(&s.routine_templates),
    );
    f.insert("updated_at".into(), fs_str(&s.updated_at));
    f
}

fn settings_from_firestore(doc: &FirestoreDocument) -> UserSettings {
    let defaults = UserSettings::default();
    let cats = read_str_array(&doc.fields, "expense_categories");
    let routines = read_str_array(&doc.fields, "routine_templates");
    let monthly = read_int(&doc.fields, "monthly_budget_paise");
    let daily = read_int(&doc.fields, "daily_budget_paise");
    let display_name = read_str(&doc.fields, "display_name");
    let currency = read_str(&doc.fields, "currency_symbol");

    UserSettings {
        display_name: if display_name.is_empty() {
            defaults.display_name
        } else {
            display_name
        },
        currency_symbol: if currency.is_empty() {
            defaults.currency_symbol
        } else {
            currency
        },
        monthly_budget_paise: if monthly > 0 {
            monthly
        } else {
            defaults.monthly_budget_paise
        },
        daily_budget_paise: if daily > 0 {
            daily
        } else {
            defaults.daily_budget_paise
        },
        expense_categories: if cats.is_empty() {
            defaults.expense_categories
        } else {
            cats
        },
        routine_templates: if routines.is_empty() {
            defaults.routine_templates
        } else {
            routines
        },
        updated_at: read_str(&doc.fields, "updated_at"),
    }
}
