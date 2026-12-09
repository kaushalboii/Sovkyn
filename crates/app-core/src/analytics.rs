use std::collections::BTreeMap;

use crate::india::{add_days_iso, month_prefix};
use crate::models::{DailyLog, Expense, SovkynVault, TodoItem, TransactionKind};

/// High-level metrics for the Today Hub dashboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodaySummary {
    pub today_date: String,
    pub today_expense_paise: i64,
    pub today_income_paise: i64,
    pub month_expense_paise: i64,
    pub month_income_paise: i64,
    pub daily_budget_paise: i64,
    pub monthly_budget_paise: i64,
    pub pending_todos_count: usize,
    pub overdue_todos_count: usize,
    pub due_today_count: usize,
    pub routine_done_count: usize,
    pub routine_total_count: usize,
    pub routine_streak_days: usize,
}

/// Aggregated spending for a single category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryTotal {
    pub category: String,
    pub amount_paise: i64,
    pub percent_x10: i64,
}

/// Computes the Today Hub metrics for a given IST date (`YYYY-MM-DD`).
pub fn compute_today_summary(vault: &SovkynVault, today_date: &str) -> TodaySummary {
    let current_month = month_prefix(today_date);

    let mut today_expense_paise = 0_i64;
    let mut today_income_paise = 0_i64;
    let mut month_expense_paise = 0_i64;
    let mut month_income_paise = 0_i64;

    for exp in &vault.expenses {
        let is_today = exp.date == today_date;
        let is_this_month = month_prefix(&exp.date) == current_month;
        match exp.kind {
            TransactionKind::Expense => {
                if is_today {
                    today_expense_paise += exp.amount_paise;
                }
                if is_this_month {
                    month_expense_paise += exp.amount_paise;
                }
            }
            TransactionKind::Income => {
                if is_today {
                    today_income_paise += exp.amount_paise;
                }
                if is_this_month {
                    month_income_paise += exp.amount_paise;
                }
            }
        }
    }

    let mut pending_todos_count = 0;
    let mut overdue_todos_count = 0;
    let mut due_today_count = 0;
    for todo in &vault.todos {
        if !todo.completed {
            pending_todos_count += 1;
            if let Some(due) = &todo.due_date {
                if !due.is_empty() {
                    if due.as_str() < today_date {
                        overdue_todos_count += 1;
                    } else if due.as_str() == today_date {
                        due_today_count += 1;
                    }
                }
            }
        }
    }

    let (routine_done_count, routine_total_count) = vault
        .daily_logs
        .iter()
        .find(|log| log.date == today_date)
        .map(|log| {
            let done = log.routines.iter().filter(|r| r.done).count();
            (done, log.routines.len())
        })
        .unwrap_or((0, vault.settings.routine_templates.len()));

    let routine_streak_days = compute_routine_streak(&vault.daily_logs, today_date);

    TodaySummary {
        today_date: today_date.to_string(),
        today_expense_paise,
        today_income_paise,
        month_expense_paise,
        month_income_paise,
        daily_budget_paise: vault.settings.daily_budget_paise,
        monthly_budget_paise: vault.settings.monthly_budget_paise,
        pending_todos_count,
        overdue_todos_count,
        due_today_count,
        routine_done_count,
        routine_total_count,
        routine_streak_days,
    }
}

/// Computes category expense breakdown for a `YYYY-MM` month prefix, sorted descending.
pub fn compute_category_breakdown(expenses: &[Expense], month_yyyymm: &str) -> Vec<CategoryTotal> {
    let mut totals: BTreeMap<String, i64> = BTreeMap::new();
    let mut grand_total = 0_i64;

    for exp in expenses {
        if exp.kind == TransactionKind::Expense && month_prefix(&exp.date) == month_yyyymm {
            *totals.entry(exp.category.clone()).or_insert(0) += exp.amount_paise;
            grand_total += exp.amount_paise;
        }
    }

    let mut rows: Vec<CategoryTotal> = totals
        .into_iter()
        .map(|(category, amount_paise)| {
            let percent_x10 = if grand_total > 0 {
                (amount_paise * 1000) / grand_total
            } else {
                0
            };
            CategoryTotal {
                category,
                amount_paise,
                percent_x10,
            }
        })
        .collect();

    rows.sort_by(|a, b| b.amount_paise.cmp(&a.amount_paise));
    rows
}

/// Counts consecutive days ending on `today_date` (or yesterday if today isn't logged yet)
/// where at least one routine habit was checked off.
pub fn compute_routine_streak(logs: &[DailyLog], today_date: &str) -> usize {
    let is_active_day = |date: &str| -> bool {
        logs.iter()
            .find(|l| l.date == date)
            .map(|l| l.routines.iter().any(|r| r.done))
            .unwrap_or(false)
    };

    let mut cursor = if is_active_day(today_date) {
        today_date.to_string()
    } else if let Some(yesterday) = add_days_iso(today_date, -1) {
        if is_active_day(&yesterday) {
            yesterday
        } else {
            return 0;
        }
    } else {
        return 0;
    };

    let mut streak = 0;
    while is_active_day(&cursor) {
        streak += 1;
        match add_days_iso(&cursor, -1) {
            Some(prev) => cursor = prev,
            None => break,
        }
    }
    streak
}

/// Daily spending bar point for the N-day chart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailySpendPoint {
    pub date: String,
    pub short_label: String,
    pub expense_paise: i64,
}

/// Daily routine activity point for the N-day habit consistency heatmap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HabitDayPoint {
    pub date: String,
    pub done: usize,
    pub total: usize,
}

/// Returns chronological daily expense totals for the last `days` ending on `today_date`.
pub fn compute_recent_daily_spend(
    expenses: &[Expense],
    today_date: &str,
    days: usize,
) -> Vec<DailySpendPoint> {
    let count = days.max(1);
    let mut out = Vec::with_capacity(count);
    for offset in (0..count).rev() {
        let Some(date) = add_days_iso(today_date, -(offset as i64)) else {
            continue;
        };
        let expense_paise: i64 = expenses
            .iter()
            .filter(|e| e.kind == TransactionKind::Expense && e.date == date)
            .map(|e| e.amount_paise)
            .sum();
        let short_label = if date.len() >= 10 {
            date[8..10].to_string()
        } else {
            date.clone()
        };
        out.push(DailySpendPoint {
            date,
            short_label,
            expense_paise,
        });
    }
    out
}

/// Returns chronological routine completion stats for the last `days` ending on `today_date`.
pub fn compute_habit_heatmap(
    logs: &[DailyLog],
    default_total: usize,
    today_date: &str,
    days: usize,
) -> Vec<HabitDayPoint> {
    let count = days.max(1);
    let mut out = Vec::with_capacity(count);
    for offset in (0..count).rev() {
        let Some(date) = add_days_iso(today_date, -(offset as i64)) else {
            continue;
        };
        let (done, total) = logs
            .iter()
            .find(|l| l.date == date)
            .map(|l| (l.routines.iter().filter(|r| r.done).count(), l.routines.len()))
            .unwrap_or((0, default_total));
        out.push(HabitDayPoint { date, done, total });
    }
    out
}

/// Returns pending todos ordered by overdue first, then priority, then due date.
pub fn sort_todos_for_display(todos: &mut [TodoItem], today_date: &str) {
    todos.sort_by(|a, b| {
        a.completed
            .cmp(&b.completed)
            .then_with(|| {
                let a_over = is_overdue(a, today_date);
                let b_over = is_overdue(b, today_date);
                b_over.cmp(&a_over)
            })
            .then_with(|| a.priority.sort_rank().cmp(&b.priority.sort_rank()))
            .then_with(|| {
                let a_due = a.due_date.as_deref().unwrap_or("9999-99-99");
                let b_due = b.due_date.as_deref().unwrap_or("9999-99-99");
                a_due.cmp(b_due)
            })
    });
}

/// Checks if a pending task has a due date strictly before `today_date`.
pub fn is_overdue(todo: &TodoItem, today_date: &str) -> bool {
    !todo.completed
        && todo
            .due_date
            .as_deref()
            .is_some_and(|d| !d.is_empty() && d < today_date)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Mood, PaymentMethod, Priority, Recurrence, RoutineEntry};

    #[test]
    fn computes_today_summary_and_streak() {
        let mut vault = SovkynVault::new_default();
        vault.expenses.push(Expense {
            id: "1".into(),
            title: "Filter Coffee".into(),
            amount_paise: 4_000,
            kind: TransactionKind::Expense,
            category: "Food & Tea".into(),
            payment_method: PaymentMethod::Upi,
            date: "2026-12-10".into(),
            note: "".into(),
            created_at: "".into(),
            updated_at: "".into(),
        });
        vault.expenses.push(Expense {
            id: "2".into(),
            title: "Groceries".into(),
            amount_paise: 120_000,
            kind: TransactionKind::Expense,
            category: "Groceries".into(),
            payment_method: PaymentMethod::Upi,
            date: "2026-12-05".into(),
            note: "".into(),
            created_at: "".into(),
            updated_at: "".into(),
        });
        vault.todos.push(TodoItem {
            id: "t1".into(),
            title: "Pay EB Bill".into(),
            priority: Priority::High,
            due_date: Some("2026-12-09".into()),
            completed: false,
            recurrence: Recurrence::None,
            category: "Bills".into(),
            notes: "".into(),
            created_at: "".into(),
            updated_at: "".into(),
        });
        vault.daily_logs.push(DailyLog {
            date: "2026-12-09".into(),
            routines: vec![RoutineEntry {
                name: "Walk".into(),
                done: true,
            }],
            did_today: "Walked".into(),
            focus_tomorrow: "".into(),
            mood: Mood::Great,
            updated_at: "".into(),
        });
        vault.daily_logs.push(DailyLog {
            date: "2026-12-10".into(),
            routines: vec![RoutineEntry {
                name: "Walk".into(),
                done: true,
            }],
            did_today: "".into(),
            focus_tomorrow: "".into(),
            mood: Mood::Steady,
            updated_at: "".into(),
        });

        let summary = compute_today_summary(&vault, "2026-12-10");
        assert_eq!(summary.today_expense_paise, 4_000);
        assert_eq!(summary.month_expense_paise, 124_000);
        assert_eq!(summary.overdue_todos_count, 1);
        assert_eq!(summary.routine_streak_days, 2);
    }
}
