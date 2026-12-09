use app_core::{
    compute_routine_streak, now_ist_iso, today_ist_date, DailyLog, Mood, RoutineEntry,
};
use leptos::prelude::*;

use crate::app::SovkynState;

#[component]
pub fn DailyLifeView(state: SovkynState) -> impl IntoView {
    let selected_date = RwSignal::new(today_ist_date());
    let custom_habit = RwSignal::new(String::new());

    let resolve_log = move |date: &str| -> DailyLog {
        let vault = state.vault.get();
        vault
            .daily_logs
            .iter()
            .find(|l| l.date == date)
            .cloned()
            .unwrap_or_else(|| {
                DailyLog::empty_for(date, &vault.settings.routine_templates, &now_ist_iso())
            })
    };

    let did_today_draft = RwSignal::new(resolve_log(&today_ist_date()).did_today);
    let focus_tomorrow_draft = RwSignal::new(resolve_log(&today_ist_date()).focus_tomorrow);
    let mood_draft = RwSignal::new(resolve_log(&today_ist_date()).mood);

    Effect::new(move |_| {
        let d = selected_date.get();
        let log = resolve_log(&d);
        did_today_draft.set(log.did_today);
        focus_tomorrow_draft.set(log.focus_tomorrow);
        mood_draft.set(log.mood);
    });

    let save_journal = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let d = selected_date.get();
        let mut log = resolve_log(&d);
        log.did_today = did_today_draft.get().trim().to_string();
        log.focus_tomorrow = focus_tomorrow_draft.get().trim().to_string();
        log.mood = mood_draft.get();
        state.upsert_daily_log(log);
        state.notify(format!("Daily log saved for {d}."), false);
    };

    let add_day_habit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = custom_habit.get().trim().to_string();
        if name.is_empty() {
            return;
        }
        let d = selected_date.get();
        let mut log = resolve_log(&d);
        log.routines.push(RoutineEntry { name, done: false });
        state.upsert_daily_log(log);
        custom_habit.set(String::new());
    };

    view! {
        <div>
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Daily Life & Routine Tracker"</h1>
                    <p class="page-sub">
                        {move || {
                            let vault = state.vault.get();
                            let streak = compute_routine_streak(&vault.daily_logs, &today_ist_date());
                            format!("Track what you did today, daily habits & next-day focus · Streak: {streak} day(s)")
                        }}
                    </p>
                </div>
                <div class="field" style="min-width: 180px;">
                    <input
                        type="date"
                        prop:value=move || selected_date.get()
                        on:input=move |ev| selected_date.set(event_target_value(&ev))
                    />
                </div>
            </div>

            <div class="grid-2">
                <div class="card">
                    <h2 class="card-title">
                        {move || format!("Routines for {}", selected_date.get())}
                    </h2>
                    {move || {
                        let d = selected_date.get();
                        let log = resolve_log(&d);
                        if log.routines.is_empty() {
                            view! { <div class="empty-state">"No routines for this day yet."</div> }.into_any()
                        } else {
                            view! {
                                <div class="list" style="margin-bottom: 14px;">
                                    {log
                                        .routines
                                        .iter()
                                        .enumerate()
                                        .map(|(idx, item)| {
                                            let snapshot = log.clone();
                                            let done = item.done;
                                            let name = item.name.clone();
                                            view! {
                                                <div class=if done { "list-item done" } else { "list-item" }>
                                                    <label class="check-row" style="flex: 1;">
                                                        <input
                                                            type="checkbox"
                                                            prop:checked=done
                                                            on:change=move |_| {
                                                                let mut next = snapshot.clone();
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

                    <form class="btn-row" on:submit=add_day_habit>
                        <input
                            type="text"
                            style="flex: 1;"
                            placeholder="Add a routine item for this day..."
                            prop:value=move || custom_habit.get()
                            on:input=move |ev| custom_habit.set(event_target_value(&ev))
                        />
                        <button type="submit" class="btn btn-sm">"+ Add"</button>
                    </form>
                </div>

                <div class="card">
                    <h2 class="card-title">"What I Did & Next Focus"</h2>
                    <form on:submit=save_journal>
                        <div class="field" style="margin-bottom: 12px;">
                            <label>"Mood / Energy"</label>
                            <select
                                prop:value=move || mood_draft.get().as_str().to_string()
                                on:change=move |ev| {
                                    mood_draft.set(Mood::from_str_lossy(&event_target_value(&ev)));
                                }
                            >
                                {Mood::ALL
                                    .into_iter()
                                    .map(|m| view! { <option value=m.as_str()>{m.label()}</option> })
                                    .collect_view()}
                            </select>
                        </div>

                        <div class="field" style="margin-bottom: 12px;">
                            <label>"What did you accomplish today?"</label>
                            <textarea
                                placeholder="Write key wins, workouts, study progress, or personal notes..."
                                prop:value=move || did_today_draft.get()
                                on:input=move |ev| did_today_draft.set(event_target_value(&ev))
                            ></textarea>
                        </div>

                        <div class="field" style="margin-bottom: 14px;">
                            <label>"Top focus for tomorrow"</label>
                            <textarea
                                placeholder="1-3 things that matter most tomorrow..."
                                prop:value=move || focus_tomorrow_draft.get()
                                on:input=move |ev| focus_tomorrow_draft.set(event_target_value(&ev))
                            ></textarea>
                        </div>

                        <button type="submit" class="btn btn-primary">"Save Daily Log"</button>
                    </form>
                </div>
            </div>

            <div class="card" style="margin-top: 16px;">
                <h2 class="card-title">"Recent Daily Logs"</h2>
                {move || {
                    let mut logs = state.vault.get().daily_logs;
                    logs.sort_by(|a, b| b.date.cmp(&a.date));
                    logs.truncate(10);
                    if logs.is_empty() {
                        view! { <div class="empty-state">"No daily logs saved yet."</div> }.into_any()
                    } else {
                        view! {
                            <div class="list">
                                {logs
                                    .into_iter()
                                    .map(|log| {
                                        let done = log.routines.iter().filter(|r| r.done).count();
                                        let total = log.routines.len();
                                        let date_click = log.date.clone();
                                        view! {
                                            <div class="list-item">
                                                <div class="list-main">
                                                    <span class="list-title">{log.date}</span>
                                                    <div class="list-meta">
                                                        <span class="badge accent">{format!("{done}/{total} habits")}</span>
                                                        <span class="badge info">{log.mood.label()}</span>
                                                        {(!log.did_today.is_empty()).then(|| view! { <span>{log.did_today}</span> })}
                                                    </div>
                                                </div>
                                                <button
                                                    class="btn btn-sm"
                                                    on:click=move |_| selected_date.set(date_click.clone())
                                                >
                                                    "Open"
                                                </button>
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
