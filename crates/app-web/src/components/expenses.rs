use app_core::{
    compute_category_breakdown, format_inr_paise, month_prefix, parse_amount_to_paise,
    today_ist_date, Expense, PaymentMethod, TransactionKind,
};
use leptos::prelude::*;

use crate::app::SovkynState;

#[component]
pub fn ExpensesView(state: SovkynState) -> impl IntoView {
    let today = today_ist_date();
    let title = RwSignal::new(String::new());
    let amount = RwSignal::new(String::new());
    let kind = RwSignal::new(TransactionKind::Expense);
    let category = RwSignal::new(
        state
            .vault
            .get_untracked()
            .settings
            .expense_categories
            .first()
            .cloned()
            .unwrap_or_else(|| "Food & Tea".into()),
    );
    let payment = RwSignal::new(PaymentMethod::Upi);
    let date = RwSignal::new(today.clone());
    let note = RwSignal::new(String::new());

    let filter_month = RwSignal::new(month_prefix(&today).to_string());
    let filter_category = RwSignal::new("ALL".to_string());
    let search_query = RwSignal::new(String::new());
    let confirm_delete_id = RwSignal::new(Option::<String>::None);

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let amount_paise = match parse_amount_to_paise(&amount.get()) {
            Ok(v) => v,
            Err(e) => {
                state.notify(e.to_string(), true);
                return;
            }
        };
        let exp = Expense {
            id: String::new(),
            title: title.get().trim().to_string(),
            amount_paise,
            kind: kind.get(),
            category: category.get(),
            payment_method: payment.get(),
            date: date.get(),
            note: note.get().trim().to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        match state.add_expense(exp) {
            Ok(()) => {
                title.set(String::new());
                amount.set(String::new());
                note.set(String::new());
            }
            Err(e) => state.notify(e.to_string(), true),
        }
    };

    view! {
        <div>
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Expenses & Income"</h1>
                    <p class="page-sub">"Exact paise accounting · India-first UPI, Cash & Card tracking"</p>
                </div>
            </div>

            <div class="card" style="margin-bottom: 16px;">
                <h2 class="card-title">"Add Entry"</h2>
                <form on:submit=on_submit>
                    <div class="form-grid">
                        <div class="field">
                            <label>"Title"</label>
                            <input
                                type="text"
                                placeholder="e.g., Milk & Vegetables"
                                prop:value=move || title.get()
                                on:input=move |ev| title.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label>"Amount (₹)"</label>
                            <input
                                type="number"
                                step="0.01"
                                min="0.01"
                                placeholder="250.00"
                                prop:value=move || amount.get()
                                on:input=move |ev| amount.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label>"Type"</label>
                            <select
                                prop:value=move || kind.get().as_str().to_string()
                                on:change=move |ev| {
                                    kind.set(TransactionKind::from_str_lossy(&event_target_value(&ev)));
                                }
                            >
                                <option value="expense">"Expense (-)"</option>
                                <option value="income">"Income (+)"</option>
                            </select>
                        </div>
                        <div class="field">
                            <label>"Category"</label>
                            <select
                                prop:value=move || category.get()
                                on:change=move |ev| category.set(event_target_value(&ev))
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
                            <label>"Payment Method"</label>
                            <select
                                prop:value=move || payment.get().as_str().to_string()
                                on:change=move |ev| {
                                    payment.set(PaymentMethod::from_str_lossy(&event_target_value(&ev)));
                                }
                            >
                                {PaymentMethod::ALL
                                    .into_iter()
                                    .map(|m| view! { <option value=m.as_str()>{m.label()}</option> })
                                    .collect_view()}
                            </select>
                        </div>
                        <div class="field">
                            <label>"Date (IST)"</label>
                            <input
                                type="date"
                                prop:value=move || date.get()
                                on:input=move |ev| date.set(event_target_value(&ev))
                            />
                        </div>
                    </div>
                    <div class="field" style="margin-top: 12px;">
                        <label>"Note (optional)"</label>
                        <input
                            type="text"
                            placeholder="Merchant, bill ref, or reminder"
                            prop:value=move || note.get()
                            on:input=move |ev| note.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="btn-row" style="margin-top: 14px;">
                        <button type="submit" class="btn btn-primary">"Save Entry"</button>
                    </div>
                </form>
            </div>

            <div class="grid-2" style="margin-bottom: 16px;">
                <div class="card">
                    <h2 class="card-title">"Filter Ledger"</h2>
                    <div class="form-grid">
                        <div class="field">
                            <label>"Month (YYYY-MM)"</label>
                            <input
                                type="text"
                                placeholder="2026-12"
                                prop:value=move || filter_month.get()
                                on:input=move |ev| filter_month.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label>"Category"</label>
                            <select
                                prop:value=move || filter_category.get()
                                on:change=move |ev| filter_category.set(event_target_value(&ev))
                            >
                                <option value="ALL">"All Categories"</option>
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
                            <label>"Search"</label>
                            <input
                                type="text"
                                placeholder="Search title or note..."
                                prop:value=move || search_query.get()
                                on:input=move |ev| search_query.set(event_target_value(&ev))
                            />
                        </div>
                    </div>
                </div>

                <div class="card">
                    <h2 class="card-title">
                        {move || format!("Category Breakdown ({})", filter_month.get())}
                    </h2>
                    {move || {
                        let vault = state.vault.get();
                        let sym = vault.settings.currency_symbol.clone();
                        let rows = compute_category_breakdown(&vault.expenses, &filter_month.get());
                        if rows.is_empty() {
                            view! {
                                <div class="empty-state">"No expenses recorded for this month yet."</div>
                            }
                                .into_any()
                        } else {
                            view! {
                                <div class="list">
                                    {rows
                                        .into_iter()
                                        .map(|row| {
                                            let pct = (row.percent_x10 / 10).clamp(0, 100);
                                            let pct_label = format!("{}.{}%", row.percent_x10 / 10, row.percent_x10 % 10);
                                            view! {
                                                <div>
                                                    <div class="list-meta" style="justify-content: space-between; color: var(--text);">
                                                        <span>{row.category}</span>
                                                        <span>
                                                            {format!("{} ({pct_label})", format_inr_paise(row.amount_paise, &sym))}
                                                        </span>
                                                    </div>
                                                    <div class="progress-track">
                                                        <div class="progress-fill" style=format!("width: {pct}%")></div>
                                                    </div>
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

            <div class="card">
                <h2 class="card-title">"Transactions"</h2>
                {move || {
                    let vault = state.vault.get();
                    let sym = vault.settings.currency_symbol.clone();
                    let m_filter = filter_month.get().trim().to_string();
                    let c_filter = filter_category.get();
                    let q = search_query.get().trim().to_ascii_lowercase();

                    let mut items: Vec<_> = vault
                        .expenses
                        .into_iter()
                        .filter(|e| {
                            (m_filter.is_empty() || e.date.starts_with(&m_filter))
                                && (c_filter == "ALL" || e.category == c_filter)
                                && (q.is_empty()
                                    || e.title.to_ascii_lowercase().contains(&q)
                                    || e.note.to_ascii_lowercase().contains(&q))
                        })
                        .collect();
                    items.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.created_at.cmp(&a.created_at)));

                    if items.is_empty() {
                        view! {
                            <div class="empty-state">"No matching transactions found."</div>
                        }
                            .into_any()
                    } else {
                        view! {
                            <div class="list">
                                {items
                                    .into_iter()
                                    .map(|exp| {
                                        let id = exp.id.clone();
                                        let id_confirm = exp.id.clone();
                                        let id_cancel = exp.id.clone();
                                        let is_income = exp.kind == TransactionKind::Income;
                                        let amt_cls = if is_income { "amount-pos" } else { "amount-neg" };
                                        let prefix = if is_income { "+" } else { "-" };
                                        let amt_text = format!(
                                            "{prefix}{}",
                                            format_inr_paise(exp.amount_paise, &sym)
                                        );
                                        view! {
                                            <div class="list-item">
                                                <div class="list-main">
                                                    <span class="list-title">{exp.title}</span>
                                                    <div class="list-meta">
                                                        <span>{exp.date}</span>
                                                        <span class="badge">{exp.category}</span>
                                                        <span class="badge info">{exp.payment_method.label()}</span>
                                                        {(!exp.note.is_empty()).then(|| view! { <span>{exp.note}</span> })}
                                                    </div>
                                                </div>
                                                <div class="btn-row">
                                                    <span class=amt_cls>{amt_text}</span>
                                                    {move || {
                                                        if confirm_delete_id.get().as_deref() == Some(&id) {
                                                            let del_id = id_confirm.clone();
                                                            view! {
                                                                <button
                                                                    class="btn btn-danger btn-sm"
                                                                    on:click=move |_| {
                                                                        state.delete_expense(del_id.clone());
                                                                        confirm_delete_id.set(None);
                                                                    }
                                                                >
                                                                    "Confirm?"
                                                                </button>
                                                                <button
                                                                    class="btn btn-sm"
                                                                    on:click=move |_| confirm_delete_id.set(None)
                                                                >
                                                                    "Cancel"
                                                                </button>
                                                            }
                                                                .into_any()
                                                        } else {
                                                            let ask_id = id_cancel.clone();
                                                            view! {
                                                                <button
                                                                    class="btn btn-sm"
                                                                    on:click=move |_| confirm_delete_id.set(Some(ask_id.clone()))
                                                                >
                                                                    "Delete"
                                                                </button>
                                                            }
                                                                .into_any()
                                                        }
                                                    }}
                                                </div>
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
    }
}
