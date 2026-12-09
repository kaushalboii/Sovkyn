use app_core::{
    compute_recent_daily_spend, compute_today_summary, format_inr_paise, is_overdue, ist_greeting,
    parse_amount_to_paise, sort_todos_for_display, today_ist_date, DailyLog, Expense,
    PaymentMethod, TransactionKind,
};
use leptos::prelude::*;

use crate::app::{ActiveTab, SovkynState};
use crate::components::ui::{BudgetRing, SpendingSparkChart};
use crate::storage;

#[component]
pub fn TodayHubView(state: SovkynState) -> impl IntoView {
    let quick_title = RwSignal::new(String::new());
    let quick_amount = RwSignal::new(String::new());
    let quick_category = RwSignal::new(
        state
            .vault
            .get_untracked()
            .settings
            .expense_categories
            .first()
            .cloned()
            .unwrap_or_else(|| "Food & Tea".into()),
    );
    let quick_payment = RwSignal::new(PaymentMethod::Upi);

    let on_quick_add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let amount_paise = match parse_amount_to_paise(&quick_amount.get()) {
            Ok(v) => v,
            Err(e) => {
                state.notify(e.to_string(), true);
                return;
            }
        };
        let exp = Expense {
            id: String::new(),
            title: quick_title.get().trim().to_string(),
            amount_paise,
            kind: TransactionKind::Expense,
            category: quick_category.get(),
            payment_method: quick_payment.get(),
            date: today_ist_date(),
            note: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        match state.add_expense(exp) {
            Ok(()) => {
                quick_title.set(String::new());
                quick_amount.set(String::new());
            }
            Err(e) => state.notify(e.to_string(), true),
        }
    };

    view! {
        <div>
            <div class="hero-banner">
                <div>
                    <h1 class="page-title">
                        {move || format!("{}, {}", ist_greeting(), state.vault.get().settings.display_name)}
                    </h1>
                    <p class="page-sub">
                        {move || format!("IST {} · Personal expense, action & daily life vault", today_ist_date())}
                    </p>
                </div>
                <div class="btn-row">
                    {move || {
                        let empty_vault = state.vault.with(|v| v.expenses.is_empty() && v.todos.is_empty());
                        empty_vault.then(|| {
                            view! {
                                <button
                                    class="btn btn-sm"
                                    on:click=move |_| {
                                        state.replace_vault(storage::sample_demo_vault());
                                        state.notify("Loaded sample data so you can explore charts!", false);
                                    }
                                >
                                    "Load Demo Data"
                                </button>
                            }
                        })
                    }}
                    <button
                        class="btn btn-sm"
                        on:click=move |_| state.active_tab.set(ActiveTab::Expenses)
                    >
                        "Full Ledger"
                    </button>
                    <button
                        class="btn btn-primary btn-sm"
                        on:click=move |_| state.active_tab.set(ActiveTab::DailyLife)
                    >
                        "Daily Journal"
                    </button>
                </div>
            </div>

            {move || {
                let vault = state.vault.get();
                let today = today_ist_date();
                let sym = vault.settings.currency_symbol.clone();
                let summary = compute_today_summary(&vault, &today);

                let daily_pct = if summary.daily_budget_paise > 0 {
                    (summary.today_expense_paise * 100) / summary.daily_budget_paise
                } else {
                    0
                };
                let month_pct = if summary.monthly_budget_paise > 0 {
                    (summary.month_expense_paise * 100) / summary.monthly_budget_paise
                } else {
                    0
                };
                let routine_pct = if summary.routine_total_count > 0 {
                    ((summary.routine_done_count * 100) / summary.routine_total_count) as i64
                } else {
                    0
                };

                view! {
                    <div class="grid-cards">
                        <div class="card">
                            <div class="stat-card-row">
                                <div>
                                    <div class="metric-label">"Spent Today"</div>
                                    <div class="metric-value">
                                        {format_inr_paise(summary.today_expense_paise, &sym)}
                                    </div>
                                    <div class="metric-sub">
                                        {format!("Target {}", format_inr_paise(summary.daily_budget_paise, &sym))}
                                    </div>
                                </div>
                                <BudgetRing percent=daily_pct danger_over=true />
                            </div>
                        </div>

                        <div class="card">
                            <div class="stat-card-row">
                                <div>
                                    <div class="metric-label">"Monthly Spend"</div>
                                    <div class="metric-value">
                                        {format_inr_paise(summary.month_expense_paise, &sym)}
                                    </div>
                                    <div class="metric-sub">
                                        {format!(
                                            "Income {}",
                                            format_inr_paise(summary.month_income_paise, &sym)
                                        )}
                                    </div>
                                </div>
                                <BudgetRing percent=month_pct danger_over=true />
                            </div>
                        </div>

                        <div class="card">
                            <div class="stat-card-row">
                                <div>
                                    <div class="metric-label">"Daily Routine"</div>
                                    <div class="metric-value">
                                        {format!("{}/{}", summary.routine_done_count, summary.routine_total_count)}
                                    </div>
                                    <div class="metric-sub">
                                        {format!("{} day active streak", summary.routine_streak_days)}
                                    </div>
                                </div>
                                <BudgetRing percent=routine_pct danger_over=false />
                            </div>
                        </div>

                        <div class="card">
                            <div class="metric-label">"Action Queue"</div>
                            <div class="metric-value">{summary.pending_todos_count}</div>
                            <div class="btn-row" style="margin-top: 6px;">
                                {(summary.overdue_todos_count > 0).then(|| view! {
                                    <span class="badge danger">{format!("{} overdue", summary.overdue_todos_count)}</span>
                                })}
                                <span class="badge info">{format!("{} due today", summary.due_today_count)}</span>
                            </div>
                        </div>
                    </div>
                }
            }}

            <div class="grid-2" style="margin-bottom: 16px;">
                <div class="card">
                    <h2 class="card-title">
                        <span>"5-Second Quick Spend"</span>
                        <span class="badge accent">"IST Today"</span>
                    </h2>
                    <form class="form-grid" on:submit=on_quick_add>
                        <div class="field">
                            <label>"Item"</label>
                            <input
                                type="text"
                                placeholder="Coffee, Auto, Groceries"
                                prop:value=move || quick_title.get()
                                on:input=move |ev| quick_title.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label>"Amount (₹)"</label>
                            <input
                                type="number"
                                step="0.01"
                                min="0.01"
                                placeholder="120"
                                prop:value=move || quick_amount.get()
                                on:input=move |ev| quick_amount.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label>"Category"</label>
                            <select
                                prop:value=move || quick_category.get()
                                on:change=move |ev| quick_category.set(event_target_value(&ev))
                            >
                                {move || {
                                    state
                                        .vault
                                        .get()
                                        .settings
                                        .expense_categories
                                        .into_iter()
                                        .map(|c| {
                                            let val = c.clone();
                                            view! { <option value=val>{c}</option> }
                                        })
                                        .collect_view()
                                }}
                            </select>
                        </div>
                        <div class="field">
                            <label>"Payment"</label>
                            <select
                                prop:value=move || quick_payment.get().as_str().to_string()
                                on:change=move |ev| {
                                    quick_payment
                                        .set(PaymentMethod::from_str_lossy(&event_target_value(&ev)));
                                }
                            >
                                {PaymentMethod::ALL
                                    .into_iter()
                                    .map(|m| view! { <option value=m.as_str()>{m.label()}</option> })
                                    .collect_view()}
                            </select>
                        </div>
                        <div class="field" style="justify-content: flex-end;">
                            <button type="submit" class="btn btn-primary">"+ Log Spend"</button>
                        </div>
                    </form>
                </div>

                <div class="card">
                    <h2 class="card-title">
                        <span>"7-Day Spending Pulse"</span>
                        <span class="badge info">"Last 7 Days"</span>
                    </h2>
                    {move || {
                        let vault = state.vault.get();
                        let today = today_ist_date();
                        let points = compute_recent_daily_spend(&vault.expenses, &today, 7);
                        view! {
                            <SpendingSparkChart
                                points=points
                                today_date=today
                                currency=vault.settings.currency_symbol
                            />
                        }
                    }}
                </div>
            </div>

            <div class="grid-2">
                <div class="card">
                    <h2 class="card-title">
                        <span>"Today's Routine Checklist"</span>
                        <button
                            class="btn btn-sm"
                            on:click=move |_| state.active_tab.set(ActiveTab::DailyLife)
                        >
                            "Journal"
                        </button>
                    </h2>
                    {move || {
                        let vault = state.vault.get();
                        let today = today_ist_date();
                        let log = vault
                            .daily_logs
                            .iter()
                            .find(|l| l.date == today)
                            .cloned()
                            .unwrap_or_else(|| {
                                DailyLog::empty_for(
                                    &today,
                                    &vault.settings.routine_templates,
                                    "",
                                )
                            });
                        if log.routines.is_empty() {
                            view! {
                                <div class="empty-state">"No routines configured yet. Add them in Vault & Cloud."</div>
                            }
                                .into_any()
                        } else {
                            view! {
                                <div class="list">
                                    {log
                                        .routines
                                        .iter()
                                        .enumerate()
                                        .map(|(idx, item)| {
                                            let log_snapshot = log.clone();
                                            let done = item.done;
                                            let name = item.name.clone();
                                            view! {
                                                <div class=if done { "list-item done" } else { "list-item" }>
                                                    <label class="check-row" style="flex: 1;">
                                                        <input
                                                            type="checkbox"
                                                            prop:checked=done
                                                            on:change=move |_| {
                                                                let mut next = log_snapshot.clone();
                                                                if let Some(entry) = next.routines.get_mut(idx) {
                                                                    entry.done = !entry.done;
                                                                }
                                                                state.upsert_daily_log(next);
                                                            }
                                                        />
                                                        <span class=if done { "list-title strike" } else { "list-title" }>
                                                            {name}
                                                        </span>
                                                    </label>
                                                </div>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            }
                                .into_any()
                        }
                    }}
                </div>

                <div class="card">
                    <h2 class="card-title">
                        <span>"Priority To-Dos"</span>
                        <button
                            class="btn btn-sm"
                            on:click=move |_| state.active_tab.set(ActiveTab::Todos)
                        >
                            "All Tasks"
                        </button>
                    </h2>
                    {move || {
                        let vault = state.vault.get();
                        let today = today_ist_date();
                        let mut pending: Vec<_> = vault
                            .todos
                            .into_iter()
                            .filter(|t| !t.completed)
                            .collect();
                        sort_todos_for_display(&mut pending, &today);
                        pending.truncate(6);

                        if pending.is_empty() {
                            view! {
                                <div class="empty-state">"All caught up! Add your next action in To-Dos."</div>
                            }
                                .into_any()
                        } else {
                            view! {
                                <div class="list">
                                    {pending
                                        .into_iter()
                                        .map(|todo| {
                                            let id = todo.id.clone();
                                            let overdue = is_overdue(&todo, &today);
                                            let badge_cls = if overdue {
                                                "badge danger"
                                            } else {
                                                match todo.priority {
                                                    app_core::Priority::High => "badge warn",
                                                    app_core::Priority::Medium => "badge info",
                                                    app_core::Priority::Low => "badge",
                                                }
                                            };
                                            let badge_txt = if overdue {
                                                "Overdue".to_string()
                                            } else {
                                                todo.priority.label().to_string()
                                            };
                                            view! {
                                                <div class="list-item">
                                                    <label class="check-row" style="flex: 1;">
                                                        <input
                                                            type="checkbox"
                                                            prop:checked=todo.completed
                                                            on:change=move |_| state.toggle_todo(id.clone())
                                                        />
                                                        <div class="list-main">
                                                            <span class="list-title">{todo.title}</span>
                                                            <div class="list-meta">
                                                                <span class=badge_cls>{badge_txt}</span>
                                                                {todo.due_date.map(|d| view! { <span>{format!("Due {d}")}</span> })}
                                                            </div>
                                                        </div>
                                                    </label>
                                                </div>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            }
                                .into_any()
                        }
                    }}
                </div>
            </div>
        </div>
    }
}
