use app_core::{is_overdue, sort_todos_for_display, today_ist_date, Priority, Recurrence, TodoItem};
use leptos::prelude::*;

use crate::app::SovkynState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TodoFilter {
    Pending,
    Completed,
    All,
}

#[component]
pub fn TodosView(state: SovkynState) -> impl IntoView {
    let today = today_ist_date();
    let title = RwSignal::new(String::new());
    let priority = RwSignal::new(Priority::Medium);
    let due_date = RwSignal::new(today.clone());
    let recurrence = RwSignal::new(Recurrence::None);
    let category = RwSignal::new("Personal".to_string());
    let notes = RwSignal::new(String::new());
    let filter = RwSignal::new(TodoFilter::Pending);
    let confirm_delete_id = RwSignal::new(Option::<String>::None);

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let due = due_date.get().trim().to_string();
        let todo = TodoItem {
            id: String::new(),
            title: title.get().trim().to_string(),
            priority: priority.get(),
            due_date: if due.is_empty() { None } else { Some(due) },
            completed: false,
            recurrence: recurrence.get(),
            category: category.get().trim().to_string(),
            notes: notes.get().trim().to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        match state.add_todo(todo) {
            Ok(()) => {
                title.set(String::new());
                notes.set(String::new());
            }
            Err(e) => state.notify(e.to_string(), true),
        }
    };

    view! {
        <div>
            <div class="page-header">
                <div>
                    <h1 class="page-title">"To-Do & Action Manager"</h1>
                    <p class="page-sub">"Priorities, due dates, overdue alerts, and recurring routines"</p>
                </div>
            </div>

            <div class="card" style="margin-bottom: 16px;">
                <h2 class="card-title">"Add Action Item"</h2>
                <form on:submit=on_submit>
                    <div class="form-grid">
                        <div class="field">
                            <label>"Task Title"</label>
                            <input
                                type="text"
                                placeholder="e.g., Pay broadband bill, Finish Rust module"
                                prop:value=move || title.get()
                                on:input=move |ev| title.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label>"Priority"</label>
                            <select
                                prop:value=move || priority.get().as_str().to_string()
                                on:change=move |ev| {
                                    priority.set(Priority::from_str_lossy(&event_target_value(&ev)));
                                }
                            >
                                {Priority::ALL
                                    .into_iter()
                                    .map(|p| view! { <option value=p.as_str()>{p.label()}</option> })
                                    .collect_view()}
                            </select>
                        </div>
                        <div class="field">
                            <label>"Due Date (optional)"</label>
                            <input
                                type="date"
                                prop:value=move || due_date.get()
                                on:input=move |ev| due_date.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label>"Repeat"</label>
                            <select
                                prop:value=move || recurrence.get().as_str().to_string()
                                on:change=move |ev| {
                                    recurrence
                                        .set(Recurrence::from_str_lossy(&event_target_value(&ev)));
                                }
                            >
                                {Recurrence::ALL
                                    .into_iter()
                                    .map(|r| view! { <option value=r.as_str()>{r.label()}</option> })
                                    .collect_view()}
                            </select>
                        </div>
                        <div class="field">
                            <label>"Tag / Area"</label>
                            <input
                                type="text"
                                placeholder="Personal, Work, Bills"
                                prop:value=move || category.get()
                                on:input=move |ev| category.set(event_target_value(&ev))
                            />
                        </div>
                    </div>
                    <div class="field" style="margin-top: 12px;">
                        <label>"Notes (optional)"</label>
                        <input
                            type="text"
                            placeholder="Steps, links, or details"
                            prop:value=move || notes.get()
                            on:input=move |ev| notes.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="btn-row" style="margin-top: 14px;">
                        <button type="submit" class="btn btn-primary">"+ Add To-Do"</button>
                    </div>
                </form>
            </div>

            <div class="card">
                <div class="card-title">
                    <span>"Your Tasks"</span>
                    <div class="btn-row">
                        <button
                            class=move || if filter.get() == TodoFilter::Pending { "btn btn-primary btn-sm" } else { "btn btn-sm" }
                            on:click=move |_| filter.set(TodoFilter::Pending)
                        >
                            "Pending"
                        </button>
                        <button
                            class=move || if filter.get() == TodoFilter::Completed { "btn btn-primary btn-sm" } else { "btn btn-sm" }
                            on:click=move |_| filter.set(TodoFilter::Completed)
                        >
                            "Completed"
                        </button>
                        <button
                            class=move || if filter.get() == TodoFilter::All { "btn btn-primary btn-sm" } else { "btn btn-sm" }
                            on:click=move |_| filter.set(TodoFilter::All)
                        >
                            "All"
                        </button>
                    </div>
                </div>

                {move || {
                    let today = today_ist_date();
                    let mut list: Vec<_> = state
                        .vault
                        .get()
                        .todos
                        .into_iter()
                        .filter(|t| match filter.get() {
                            TodoFilter::Pending => !t.completed,
                            TodoFilter::Completed => t.completed,
                            TodoFilter::All => true,
                        })
                        .collect();
                    sort_todos_for_display(&mut list, &today);

                    if list.is_empty() {
                        view! { <div class="empty-state">"No tasks in this view."</div> }.into_any()
                    } else {
                        view! {
                            <div class="list">
                                {list
                                    .into_iter()
                                    .map(|todo| {
                                        let id = todo.id.clone();
                                        let id_toggle = todo.id.clone();
                                        let id_confirm = todo.id.clone();
                                        let id_ask = todo.id.clone();
                                        let overdue = is_overdue(&todo, &today);
                                        let prio_cls = match todo.priority {
                                            Priority::High => "badge warn",
                                            Priority::Medium => "badge info",
                                            Priority::Low => "badge",
                                        };
                                        view! {
                                            <div class=if todo.completed { "list-item done" } else { "list-item" }>
                                                <label class="check-row" style="flex: 1;">
                                                    <input
                                                        type="checkbox"
                                                        prop:checked=todo.completed
                                                        on:change=move |_| state.toggle_todo(id_toggle.clone())
                                                    />
                                                    <div class="list-main">
                                                        <span class=if todo.completed { "list-title strike" } else { "list-title" }>
                                                            {todo.title}
                                                        </span>
                                                        <div class="list-meta">
                                                            <span class=prio_cls>{todo.priority.label()}</span>
                                                            {overdue.then(|| view! { <span class="badge danger">"Overdue"</span> })}
                                                            {todo.due_date.map(|d| view! { <span>{format!("Due: {d}")}</span> })}
                                                            {(todo.recurrence != Recurrence::None).then(|| view! {
                                                                <span class="badge accent">{todo.recurrence.label()}</span>
                                                            })}
                                                            {(!todo.category.is_empty()).then(|| view! { <span class="badge">{todo.category}</span> })}
                                                            {(!todo.notes.is_empty()).then(|| view! { <span>{todo.notes}</span> })}
                                                        </div>
                                                    </div>
                                                </label>
                                                <div class="btn-row">
                                                    {move || {
                                                        if confirm_delete_id.get().as_deref() == Some(&id) {
                                                            let del_id = id_confirm.clone();
                                                            view! {
                                                                <button
                                                                    class="btn btn-danger btn-sm"
                                                                    on:click=move |_| {
                                                                        state.delete_todo(del_id.clone());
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
                                                            let ask_id = id_ask.clone();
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
