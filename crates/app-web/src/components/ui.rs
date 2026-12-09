use app_core::{format_inr_paise, CategoryTotal, DailySpendPoint, HabitDayPoint};
use leptos::prelude::*;

/// Renders crisp 18x18 inline SVG icons with zero external asset dependency.
pub fn nav_icon(name: &'static str) -> impl IntoView {
    let path = match name {
        "hub" => "M3 13h8V3H3v10zm0 8h8v-6H3v6zm10 0h8V11h-8v10zm0-18v6h8V3h-8z",
        "wallet" => "M21 7H5a2 2 0 0 1 0-4h14v2H5v2h16a1 1 0 0 1 1 1v10a2 2 0 0 1-2 2H5a3 3 0 0 1-3-3V5a3 3 0 0 1 3-3h14v2",
        "tasks" => "M9 11l3 3L22 4M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11",
        "life" => "M12 3v2m0 14v2m9-9h-2M5 12H3m15.36 6.36-1.41-1.41M7.05 7.05 5.64 5.64m12.72 0-1.41 1.41M7.05 16.95l-1.41 1.41M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z",
        "vault" => "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z",
        "sun" => "M12 3v2m0 14v2m9-9h-2M5 12H3m15.36 6.36-1.41-1.41M7.05 7.05 5.64 5.64m12.72 0-1.41 1.41M7.05 16.95l-1.41 1.41M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z",
        _ => "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20z",
    };

    view! {
        <svg
            width="17"
            height="17"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
        >
            <path d=path />
        </svg>
    }
}

/// Circular SVG progress ring for budget & completion percentages.
#[component]
pub fn BudgetRing(percent: i64, danger_over: bool) -> impl IntoView {
    let clamped = percent.clamp(0, 100);
    let radius = 25.0_f64;
    let circumference = 2.0 * std::f64::consts::PI * radius;
    let dash_offset = circumference * (1.0 - (clamped as f64 / 100.0));
    let stroke_color = if danger_over && percent >= 100 {
        "var(--danger)"
    } else if danger_over && percent >= 80 {
        "var(--amber)"
    } else {
        "var(--accent)"
    };

    view! {
        <div class="ring-wrap">
            <svg width="64" height="64" viewBox="0 0 64 64">
                <circle
                    cx="32"
                    cy="32"
                    r="25"
                    fill="none"
                    stroke="var(--bg-input)"
                    stroke-width="6"
                />
                <circle
                    cx="32"
                    cy="32"
                    r="25"
                    fill="none"
                    stroke=stroke_color
                    stroke-width="6"
                    stroke-linecap="round"
                    stroke-dasharray=format!("{circumference:.2}")
                    stroke-dashoffset=format!("{dash_offset:.2}")
                    transform="rotate(-90 32 32)"
                />
            </svg>
            <span class="ring-label">{format!("{percent}%")}</span>
        </div>
    }
}

/// 7-day spending bar chart built in pure Rust + HTML/CSS.
#[component]
pub fn SpendingSparkChart(
    points: Vec<DailySpendPoint>,
    today_date: String,
    currency: String,
) -> impl IntoView {
    let max_val = points
        .iter()
        .map(|p| p.expense_paise)
        .max()
        .unwrap_or(0)
        .max(1);

    view! {
        <div class="spark-grid">
            {points
                .into_iter()
                .map(|pt| {
                    let h_pct = if pt.expense_paise == 0 {
                        3
                    } else {
                        ((pt.expense_paise * 100) / max_val).clamp(8, 100)
                    };
                    let is_today = pt.date == today_date;
                    let cls = if is_today { "spark-bar today" } else { "spark-bar" };
                    let tip = format!(
                        "{}: {}",
                        pt.date,
                        format_inr_paise(pt.expense_paise, &currency)
                    );
                    view! {
                        <div class="spark-col" title=tip>
                            <div class="spark-bar-wrap">
                                <div class=cls style=format!("height: {h_pct}%")></div>
                            </div>
                            <span class="spark-day">{pt.short_label}</span>
                        </div>
                    }
                })
                .collect_view()}
        </div>
    }
}

const DONUT_COLORS: [&str; 6] = [
    "#10b981", "#38bdf8", "#f59e0b", "#a78bfa", "#f43f5e", "#64748b",
];

/// SVG multi-segment donut chart for monthly expense categories.
#[component]
pub fn CategoryDonut(rows: Vec<CategoryTotal>, currency: String) -> impl IntoView {
    let total_paise: i64 = rows.iter().map(|r| r.amount_paise).sum();
    let radius = 44.0_f64;
    let circumference = 2.0 * std::f64::consts::PI * radius;

    let mut offset_acc = 0.0_f64;
    let segments: Vec<_> = rows
        .iter()
        .take(6)
        .enumerate()
        .map(|(idx, row)| {
            let frac = if total_paise > 0 {
                row.amount_paise as f64 / total_paise as f64
            } else {
                0.0
            };
            let len = circumference * frac;
            let offset = -offset_acc;
            offset_acc += len;
            (
                DONUT_COLORS[idx % DONUT_COLORS.len()],
                len,
                offset,
                row.category.clone(),
                row.amount_paise,
                row.percent_x10,
            )
        })
        .collect();

    view! {
        <div class="donut-layout">
            <div style="position: relative; width: 124px; height: 124px; flex-shrink: 0; display: grid; place-items: center;">
                <svg width="124" height="124" viewBox="0 0 124 124">
                    <circle
                        cx="62"
                        cy="62"
                        r="44"
                        fill="none"
                        stroke="var(--bg-input)"
                        stroke-width="14"
                    />
                    {segments
                        .iter()
                        .map(|(color, len, offset, _, _, _)| {
                            view! {
                                <circle
                                    cx="62"
                                    cy="62"
                                    r="44"
                                    fill="none"
                                    stroke=*color
                                    stroke-width="14"
                                    stroke-dasharray=format!("{len:.2} {circumference:.2}")
                                    stroke-dashoffset=format!("{offset:.2}")
                                    transform="rotate(-90 62 62)"
                                />
                            }
                        })
                        .collect_view()}
                </svg>
                <div style="position: absolute; text-align: center; pointer-events: none;">
                    <div class="metric-label" style="font-size: 0.62rem;">"Total"</div>
                    <div class="tabular" style="font-size: 0.78rem; font-weight: 750;">
                        {format_inr_paise(total_paise, &currency)}
                    </div>
                </div>
            </div>

            <div class="list" style="flex: 1; min-width: 190px; gap: 7px;">
                {segments
                    .into_iter()
                    .map(|(color, _, _, cat, amt, pct_x10)| {
                        view! {
                            <div class="list-meta" style="justify-content: space-between; color: var(--text);">
                                <span style="display: inline-flex; align-items: center; gap: 7px;">
                                    <span style=format!("width: 9px; height: 9px; border-radius: 3px; background: {color}; display: inline-block;")></span>
                                    <span>{cat}</span>
                                </span>
                                <span class="tabular" style="font-weight: 600;">
                                    {format!("{} ({}.{}%)", format_inr_paise(amt, &currency), pct_x10 / 10, pct_x10 % 10)}
                                </span>
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

/// 28-day habit consistency heatmap grid.
#[component]
pub fn HabitHeatmap(days: Vec<HabitDayPoint>) -> impl IntoView {
    view! {
        <div>
            <div class="heatmap-grid">
                {days
                    .into_iter()
                    .map(|day| {
                        let cls = if day.done == 0 || day.total == 0 {
                            "heat-cell"
                        } else if day.done >= day.total {
                            "heat-cell heat-3"
                        } else if day.done * 2 >= day.total {
                            "heat-cell heat-2"
                        } else {
                            "heat-cell heat-1"
                        };
                        let tip = format!("{}: {}/{} routines", day.date, day.done, day.total);
                        view! { <div class=cls title=tip></div> }
                    })
                    .collect_view()}
            </div>
            <div class="list-meta" style="margin-top: 8px; justify-content: flex-end;">
                <span>"Less"</span>
                <span class="heat-cell" style="width: 12px; height: 12px;"></span>
                <span class="heat-cell heat-1" style="width: 12px; height: 12px;"></span>
                <span class="heat-cell heat-2" style="width: 12px; height: 12px;"></span>
                <span class="heat-cell heat-3" style="width: 12px; height: 12px;"></span>
                <span>"All Done"</span>
            </div>
        </div>
    }
}
