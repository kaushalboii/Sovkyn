pub mod analytics;
pub mod export;
pub mod firebase;
pub mod india;
pub mod models;

pub use analytics::{
    compute_category_breakdown, compute_habit_heatmap, compute_recent_daily_spend,
    compute_routine_streak, compute_today_summary, is_overdue, sort_todos_for_display,
    CategoryTotal, DailySpendPoint, HabitDayPoint, TodaySummary,
};
pub use export::{export_expenses_csv, export_todos_csv, export_vault_json, import_vault_json};
pub use firebase::{FirebaseClient, FirebaseConfig, FirebaseSession};
pub use india::{
    add_days_iso, format_indian_integer, format_inr_paise, ist_greeting, month_prefix,
    next_recurrence_date, now_ist_iso, parse_amount_to_paise, today_ist_date,
};
pub use models::{
    CoreError, DailyLog, Expense, Mood, PaymentMethod, Priority, Recurrence, RoutineEntry,
    SovkynVault, TodoItem, TransactionKind, UserSettings,
};
