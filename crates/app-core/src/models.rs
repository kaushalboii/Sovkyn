use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors produced by `app-core` validation, backup parsing, or Firebase sync.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("validation error: {0}")]
    Validation(String),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("network error: {0}")]
    Network(String),

    #[error("firebase auth error ({code}): {message}")]
    FirebaseAuth { code: String, message: String },

    #[error("firebase firestore error ({status}): {message}")]
    Firestore { status: u16, message: String },
}

/// Transaction direction for an entry in the expense ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TransactionKind {
    #[default]
    Expense,
    Income,
}

impl TransactionKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Expense => "expense",
            Self::Income => "income",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "income" => Self::Income,
            _ => Self::Expense,
        }
    }
}

/// Payment instrument used for a transaction, tailored for India-first tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PaymentMethod {
    #[default]
    Upi,
    Cash,
    DebitCard,
    CreditCard,
    NetBanking,
}

impl PaymentMethod {
    pub const ALL: [Self; 5] = [
        Self::Upi,
        Self::Cash,
        Self::DebitCard,
        Self::CreditCard,
        Self::NetBanking,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Upi => "UPI",
            Self::Cash => "Cash",
            Self::DebitCard => "Debit Card",
            Self::CreditCard => "Credit Card",
            Self::NetBanking => "NetBanking",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Upi => "upi",
            Self::Cash => "cash",
            Self::DebitCard => "debit_card",
            Self::CreditCard => "credit_card",
            Self::NetBanking => "net_banking",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cash" => Self::Cash,
            "debit_card" => Self::DebitCard,
            "credit_card" => Self::CreditCard,
            "net_banking" => Self::NetBanking,
            _ => Self::Upi,
        }
    }
}

/// Single financial record stored with exact integer paise to prevent float drift.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expense {
    pub id: String,
    pub title: String,
    pub amount_paise: i64,
    pub kind: TransactionKind,
    pub category: String,
    pub payment_method: PaymentMethod,
    /// ISO date in IST (`YYYY-MM-DD`).
    pub date: String,
    pub note: String,
    pub created_at: String,
    pub updated_at: String,
}

impl Expense {
    /// Validates required invariants before persisting locally or to Firestore.
    pub fn validate(&self) -> Result<(), CoreError> {
        let title = self.title.trim();
        if title.is_empty() || title.len() > 140 {
            return Err(CoreError::Validation(
                "Title must be between 1 and 140 characters.".into(),
            ));
        }
        let category = self.category.trim();
        if category.is_empty() || category.len() > 60 {
            return Err(CoreError::Validation(
                "Category must be between 1 and 60 characters.".into(),
            ));
        }
        if self.amount_paise <= 0 {
            return Err(CoreError::Validation(
                "Amount must be greater than zero.".into(),
            ));
        }
        if !is_valid_iso_date(&self.date) {
            return Err(CoreError::Validation(
                "Date must use YYYY-MM-DD format.".into(),
            ));
        }
        Ok(())
    }
}

/// Urgency level for a to-do task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    High,
    #[default]
    Medium,
    Low,
}

impl Priority {
    pub const ALL: [Self; 3] = [Self::High, Self::Medium, Self::Low];

    pub fn label(&self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "high" => Self::High,
            "low" => Self::Low,
            _ => Self::Medium,
        }
    }

    pub fn sort_rank(&self) -> u8 {
        match self {
            Self::High => 0,
            Self::Medium => 1,
            Self::Low => 2,
        }
    }
}

/// Optional automatic recurrence schedule when completing a to-do item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Recurrence {
    #[default]
    None,
    Daily,
    Weekly,
    Monthly,
}

impl Recurrence {
    pub const ALL: [Self; 4] = [Self::None, Self::Daily, Self::Weekly, Self::Monthly];

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "One-time",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "daily" => Self::Daily,
            "weekly" => Self::Weekly,
            "monthly" => Self::Monthly,
            _ => Self::None,
        }
    }
}

/// Actionable task in the user's daily/weekly to-do manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoItem {
    pub id: String,
    pub title: String,
    pub priority: Priority,
    /// Optional IST due date (`YYYY-MM-DD`).
    pub due_date: Option<String>,
    pub completed: bool,
    pub recurrence: Recurrence,
    pub category: String,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

impl TodoItem {
    pub fn validate(&self) -> Result<(), CoreError> {
        let title = self.title.trim();
        if title.is_empty() || title.len() > 200 {
            return Err(CoreError::Validation(
                "Task title must be between 1 and 200 characters.".into(),
            ));
        }
        if let Some(date) = &self.due_date {
            if !date.is_empty() && !is_valid_iso_date(date) {
                return Err(CoreError::Validation(
                    "Due date must use YYYY-MM-DD format.".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Single daily habit / routine check-in within a day's log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineEntry {
    pub name: String,
    pub done: bool,
}

/// Self-reported daily mood/energy level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Great,
    #[default]
    Steady,
    Tired,
    Stressed,
}

impl Mood {
    pub const ALL: [Self; 4] = [Self::Great, Self::Steady, Self::Tired, Self::Stressed];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Great => "Great",
            Self::Steady => "Steady",
            Self::Tired => "Tired",
            Self::Stressed => "Stressed",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Great => "great",
            Self::Steady => "steady",
            Self::Tired => "tired",
            Self::Stressed => "stressed",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "great" => Self::Great,
            "tired" => Self::Tired,
            "stressed" => Self::Stressed,
            _ => Self::Steady,
        }
    }
}

/// Daily life record for a single IST calendar day (`YYYY-MM-DD`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyLog {
    /// Document key (`YYYY-MM-DD`).
    pub date: String,
    pub routines: Vec<RoutineEntry>,
    pub did_today: String,
    pub focus_tomorrow: String,
    pub mood: Mood,
    pub updated_at: String,
}

impl DailyLog {
    pub fn empty_for(date: &str, routine_templates: &[String], now_iso: &str) -> Self {
        Self {
            date: date.to_string(),
            routines: routine_templates
                .iter()
                .map(|name| RoutineEntry {
                    name: name.clone(),
                    done: false,
                })
                .collect(),
            did_today: String::new(),
            focus_tomorrow: String::new(),
            mood: Mood::Steady,
            updated_at: now_iso.to_string(),
        }
    }
}

/// User-customizable settings, budget limits, and routine templates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserSettings {
    pub display_name: String,
    pub currency_symbol: String,
    pub monthly_budget_paise: i64,
    pub daily_budget_paise: i64,
    pub expense_categories: Vec<String>,
    pub routine_templates: Vec<String>,
    pub updated_at: String,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            display_name: "Personal Vault".into(),
            currency_symbol: "₹".into(),
            monthly_budget_paise: 30_000 * 100, // ₹30,000.00
            daily_budget_paise: 1_000 * 100,    // ₹1,000.00
            expense_categories: vec![
                "Food & Tea".into(),
                "Groceries".into(),
                "Travel & Fuel".into(),
                "Bills & Recharge".into(),
                "Health".into(),
                "Shopping".into(),
                "Learning".into(),
                "Salary / Freelance".into(),
                "Other".into(),
            ],
            routine_templates: vec![
                "Morning Walk / Exercise".into(),
                "Deep Work / Study (90 min)".into(),
                "Log All Expenses".into(),
                "Drink 3L Water".into(),
                "Plan Tomorrow Before Sleep".into(),
            ],
            updated_at: String::new(),
        }
    }
}

/// Complete portable snapshot of a user's Sovkyn vault for local storage and backups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SovkynVault {
    pub schema_version: u32,
    pub expenses: Vec<Expense>,
    pub todos: Vec<TodoItem>,
    pub daily_logs: Vec<DailyLog>,
    pub settings: UserSettings,
}

impl SovkynVault {
    pub const CURRENT_SCHEMA_VERSION: u32 = 1;

    pub fn new_default() -> Self {
        Self {
            schema_version: Self::CURRENT_SCHEMA_VERSION,
            expenses: Vec::new(),
            todos: Vec::new(),
            daily_logs: Vec::new(),
            settings: UserSettings::default(),
        }
    }
}

/// Validates strict `YYYY-MM-DD` calendar date formatting.
pub fn is_valid_iso_date(date: &str) -> bool {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
}
