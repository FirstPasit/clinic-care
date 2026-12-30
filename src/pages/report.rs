use yew::prelude::*;
use std::collections::{HashMap, HashSet};
use chrono::prelude::*;
use crate::store::Store;
use crate::models::{DrugItem, Expense, TreatmentRecord};

const EXPENSE_COLORS: [&str; 7] = [
    "#0f766e", // teal
    "#2563eb", // blue
    "#d97706", // amber
    "#dc2626", // red
    "#7c3aed", // violet
    "#0891b2", // cyan
    "#64748b", // slate
];

const DIAG_COLORS: [&str; 6] = [
    "#0f766e", "#0d9488", "#14b8a6", "#2563eb", "#3b82f6", "#64748b",
];

#[derive(Clone)]
struct DonutSlice {
    label: String,
    value: f64,
    color: String,
}

#[derive(Clone)]
struct MonthPoint {
    ym: String,
    label: String,
    revenue: f64,
    expense: f64,
    visits: usize,
}

#[derive(Clone)]
struct TxRow {
    timestamp: DateTime<Local>,
    is_income: bool,
    tag: String,
    title: String,
    detail: String,
    amount: f64,
}

#[function_component(Report)]
pub fn report() -> Html {
    let records = Store::get_records();
    let expenses = Store::get_expenses();
    let patients = Store::get_patients();
    let drugs = Store::get_drugs();

    // Available months from BOTH treatment records and expenses
    let mut month_set: HashSet<String> = HashSet::new();
    for r in &records {
        month_set.insert(r.date.with_timezone(&Local).format("%Y-%m").to_string());
    }
    for e in &expenses {
        month_set.insert(e.date.with_timezone(&Local).format("%Y-%m").to_string());
    }
    let current_month = Local::now().format("%Y-%m").to_string();
    month_set.insert(current_month.clone());

    let mut months: Vec<String> = month_set.into_iter().collect();
    months.sort();
    months.reverse();

    let selected_month = use_state(|| current_month.clone());
    let (sel_year, sel_month) = parse_ym(&selected_month);
    let (prev_year, prev_month) = prev_ym(sel_year, sel_month);

    // Filter selected month
    let month_records: Vec<&TreatmentRecord> = records
        .iter()
        .filter(|r| {
            let d = r.date.with_timezone(&Local);
            d.year() == sel_year && d.month() == sel_month
        })
        .collect();

    let month_expenses: Vec<&Expense> = expenses
        .iter()
        .filter(|e| {
            let d = e.date.with_timezone(&Local);
            d.year() == sel_year && d.month() == sel_month
        })
        .collect();

    // Filter previous month for MoM comparison
    let prev_revenue: f64 = records
        .iter()
        .filter(|r| {
            let d = r.date.with_timezone(&Local);
            d.year() == prev_year && d.month() == prev_month
        })
        .map(|r| sanitize_positive(r.price))
        .sum();
    let prev_visits = records
        .iter()
        .filter(|r| {
            let d = r.date.with_timezone(&Local);
            d.year() == prev_year && d.month() == prev_month
        })
        .count();
    let prev_expense: f64 = expenses
        .iter()
        .filter(|e| {
            let d = e.date.with_timezone(&Local);
            d.year() == prev_year && d.month() == prev_month
        })
        .map(|e| sanitize_positive(e.amount))
        .sum();
    let prev_profit = prev_revenue - prev_expense;

    // Selected month KPIs
    let total_revenue: f64 = month_records.iter().map(|r| sanitize_positive(r.price)).sum();
    let total_expense: f64 = month_expenses.iter().map(|e| sanitize_positive(e.amount)).sum();
    let net_profit = total_revenue - total_expense;
    let total_visits = month_records.len();
    let unique_patient_count = month_records
        .iter()
        .map(|r| r.patient_id.as_str())
        .collect::<HashSet<_>>()
        .len();
    let avg_per_visit = if total_visits > 0 {
        total_revenue / total_visits as f64
    } else {
        0.0
    };
    let profit_margin = if total_revenue > 0.0 {
        (net_profit / total_revenue) * 100.0
    } else {
        0.0
    };
    let expense_ratio = if total_revenue > 0.0 {
        (total_expense / total_revenue) * 100.0
    } else if total_expense > 0.0 {
        100.0
    } else {
        0.0
    };

    // Expense breakdown by category
    let mut expense_by_cat: HashMap<String, f64> = HashMap::new();
    for e in &month_expenses {
        let key = if e.category.trim().is_empty() {
            "อื่นๆ".to_string()
        } else {
            e.category.trim().to_string()
        };
        *expense_by_cat.entry(key).or_insert(0.0) += sanitize_positive(e.amount);
    }
    let mut expense_cat_sorted: Vec<(String, f64)> = expense_by_cat.into_iter().collect();
    expense_cat_sorted.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let expense_slices: Vec<DonutSlice> = expense_cat_sorted
        .iter()
        .enumerate()
        .map(|(i, (cat, amt))| DonutSlice {
            label: cat.clone(),
            value: *amt,
            color: EXPENSE_COLORS[i % EXPENSE_COLORS.len()].to_string(),
        })
        .collect();

    // Revenue mix estimate: drug cost (from inventory sell_price) vs service/other fee
    let (est_drug_revenue, est_service_revenue) = estimate_revenue_mix(&month_records, &drugs);
    let revenue_mix_slices: Vec<DonutSlice> = [
        ("ค่ายาและเวชภัณฑ์ (ประมาณ)", est_drug_revenue, "#0f766e"),
        ("ค่าบริการ/อื่นๆ (ประมาณ)", est_service_revenue, "#2563eb"),
    ]
    .iter()
    .filter(|(_, v, _)| *v > 0.0)
    .map(|(label, value, color)| DonutSlice {
        label: (*label).to_string(),
        value: *value,
        color: (*color).to_string(),
    })
    .collect();

    // 6-month trend ending at selected month
    let mut trend_points: Vec<MonthPoint> = Vec::with_capacity(6);
    for offset in (0..6).rev() {
        let (y, m) = subtract_months(sel_year, sel_month, offset);
        let rev: f64 = records
            .iter()
            .filter(|r| {
                let d = r.date.with_timezone(&Local);
                d.year() == y && d.month() == m
            })
            .map(|r| sanitize_positive(r.price))
            .sum();
        let exp: f64 = expenses
            .iter()
            .filter(|e| {
                let d = e.date.with_timezone(&Local);
                d.year() == y && d.month() == m
            })
            .map(|e| sanitize_positive(e.amount))
            .sum();
        let vis = records
            .iter()
            .filter(|r| {
                let d = r.date.with_timezone(&Local);
                d.year() == y && d.month() == m
            })
            .count();
        trend_points.push(MonthPoint {
            ym: format!("{}-{:02}", y, m),
            label: format_month_short(m),
            revenue: rev,
            expense: exp,
            visits: vis,
        });
    }

    // Full daily cashflow for all days of selected month
    let num_days = days_in_month(sel_year, sel_month);
    let mut daily_rev = vec![0.0_f64; num_days as usize];
    let mut daily_exp = vec![0.0_f64; num_days as usize];
    let mut daily_vis = vec![0u32; num_days as usize];

    for r in &month_records {
        let day = r.date.with_timezone(&Local).day() as usize;
        if day >= 1 && day <= num_days as usize {
            daily_rev[day - 1] += sanitize_positive(r.price);
            daily_vis[day - 1] += 1;
        }
    }
    for e in &month_expenses {
        let day = e.date.with_timezone(&Local).day() as usize;
        if day >= 1 && day <= num_days as usize {
            daily_exp[day - 1] += sanitize_positive(e.amount);
        }
    }

    let active_days = daily_vis.iter().filter(|&&v| v > 0).count();
    let peak_day_info = daily_rev
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .filter(|(_, &v)| v > 0.0)
        .map(|(idx, &v)| (idx + 1, v));
    let avg_active_day = if active_days > 0 {
        total_revenue / active_days as f64
    } else {
        0.0
    };

    // Top diagnoses
    let mut diag_counts: HashMap<String, u32> = HashMap::new();
    for r in &month_records {
        let trimmed = r.diagnosis.trim();
        if !trimmed.is_empty() {
            *diag_counts.entry(trimmed.to_string()).or_insert(0) += 1;
        }
    }
    let mut diag_sorted: Vec<(String, u32)> = diag_counts.into_iter().collect();
    diag_sorted.sort_by(|a, b| b.1.cmp(&a.1));
    let total_diag_count: u32 = diag_sorted.iter().map(|(_, c)| *c).sum();

    // Weekday breakdown (Mon=0..Sun=6)
    let weekday_labels = ["จ.", "อ.", "พ.", "พฤ.", "ศ.", "ส.", "อา."];
    let mut weekday_visits = [0u32; 7];
    let mut weekday_rev = [0.0_f64; 7];
    for r in &month_records {
        let idx = r.date.with_timezone(&Local).weekday().num_days_from_monday() as usize;
        weekday_visits[idx] += 1;
        weekday_rev[idx] += sanitize_positive(r.price);
    }

    // Time-of-day breakdown
    let mut slot_morning = 0u32;   // 05:00 - 11:59
    let mut slot_afternoon = 0u32; // 12:00 - 16:59
    let mut slot_evening = 0u32;   // 17:00 - 04:59
    for r in &month_records {
        let hour = r.date.with_timezone(&Local).hour();
        if (5..12).contains(&hour) {
            slot_morning += 1;
        } else if (12..17).contains(&hour) {
            slot_afternoon += 1;
        } else {
            slot_evening += 1;
        }
    }

    // Unified recent transactions (income + expense)
    let mut tx_rows: Vec<TxRow> = Vec::new();
    for r in &month_records {
        let patient_name = patients
            .iter()
            .find(|p| p.id == r.patient_id)
            .map(|p| format!("{}{} {}", p.title, p.first_name, p.last_name))
            .unwrap_or_else(|| "ผู้ป่วยทั่วไป".to_string());
        let detail = if r.diagnosis.trim().is_empty() {
            "ตรวจรักษาทั่วไป".to_string()
        } else {
            r.diagnosis.clone()
        };
        tx_rows.push(TxRow {
            timestamp: r.date.with_timezone(&Local),
            is_income: true,
            tag: "รายรับ".to_string(),
            title: patient_name,
            detail,
            amount: sanitize_positive(r.price),
        });
    }
    for e in &month_expenses {
        tx_rows.push(TxRow {
            timestamp: e.date.with_timezone(&Local),
            is_income: false,
            tag: e.category.clone(),
            title: if e.description.trim().is_empty() {
                e.category.clone()
            } else {
                e.description.clone()
            },
            detail: e.note.clone(),
            amount: sanitize_positive(e.amount),
        });
    }
    tx_rows.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

    // Cashflow meter split (relative to total_revenue, or 100% expense if revenue == 0)
    let (meter_exp_pct, meter_profit_pct) = if total_revenue > 0.0 {
        let exp_pct = ((total_expense / total_revenue) * 100.0).clamp(0.0, 100.0);
        let prof_pct = (100.0 - exp_pct).max(0.0);
        (exp_pct, prof_pct)
    } else if total_expense > 0.0 {
        (100.0, 0.0)
    } else {
        (0.0, 0.0)
    };

    let on_print = Callback::from(|_: MouseEvent| {
        wasm_bindgen_futures::spawn_local(async {
            let _ = crate::tauri_bridge::print_document().await;
        });
    });

    html! {
        <div class="fin-dashboard">
            // Top Sub-navigation Tabs
            <div class="subpage-tabs no-print" style="margin-bottom: 0; width: fit-content;">
                <yew_router::prelude::Link<crate::Route> to={crate::Route::Report} classes="subpage-tab active">
                    { "📊 แดชบอร์ดรายรับ-รายจ่าย" }
                </yew_router::prelude::Link<crate::Route>>
                <yew_router::prelude::Link<crate::Route> to={crate::Route::Expenses} classes="subpage-tab">
                    { "💰 บันทึกค่าใช้จ่าย" }
                </yew_router::prelude::Link<crate::Route>>
            </div>

            // Header + Month Picker + Print
            <div class="page-header flex justify-between items-center flex-wrap gap-4" style="margin-bottom: 0;">
                <div>
                    <h1 class="page-title" style="margin-bottom: 0.15rem;">{ "📊 แดชบอร์ดรายรับ-รายจ่าย" }</h1>
                    <p class="page-subtitle">
                        { format!("ภาพรวมการเงินและการรักษาประจำเดือน {}", format_month_thai(&selected_month)) }
                    </p>
                </div>

                <div class="flex items-center gap-3 flex-wrap no-print">
                    <select
                        style="min-width: 210px;"
                        onchange={{
                            let selected_month = selected_month.clone();
                            move |e: Event| {
                                let select: web_sys::HtmlSelectElement = e.target_unchecked_into();
                                selected_month.set(select.value());
                            }
                        }}
                    >
                        { for months.iter().map(|m| {
                            html! {
                                <option value={m.clone()} selected={*selected_month == *m}>
                                    { format_month_thai(m) }
                                </option>
                            }
                        })}
                    </select>
                    <button type="button" class="btn btn-primary" onclick={on_print}>
                        { "🖨️ พิมพ์รายงาน" }
                    </button>
                </div>
            </div>

            // Row 0: 4 KPI Cards with Month-over-Month Deltas
            <div class="fin-kpi-grid">
                <div class="fin-kpi-card income">
                    <div class="fin-kpi-top">
                        <span class="fin-kpi-label">{ "รายรับรวม" }</span>
                        <span class="fin-kpi-icon">{ "💵" }</span>
                    </div>
                    <div class="fin-kpi-value income">{ format_baht(total_revenue) }</div>
                    <div class="fin-kpi-foot">
                        { render_delta_badge(total_revenue, prev_revenue, true) }
                        <span>{ "เทียบเดือนก่อน" }</span>
                    </div>
                </div>

                <div class="fin-kpi-card expense">
                    <div class="fin-kpi-top">
                        <span class="fin-kpi-label">{ "รายจ่ายรวม" }</span>
                        <span class="fin-kpi-icon">{ "💸" }</span>
                    </div>
                    <div class="fin-kpi-value expense">{ format_baht(total_expense) }</div>
                    <div class="fin-kpi-foot">
                        { render_delta_badge(total_expense, prev_expense, false) }
                        <span>{ format!("{} รายการ", month_expenses.len()) }</span>
                    </div>
                </div>

                <div class={classes!("fin-kpi-card", if net_profit >= 0.0 { "profit" } else { "loss" })}>
                    <div class="fin-kpi-top">
                        <span class="fin-kpi-label">{ if net_profit >= 0.0 { "กำไรสุทธิ" } else { "ขาดทุนสุทธิ" } }</span>
                        <span class="fin-kpi-icon">{ if net_profit >= 0.0 { "📈" } else { "📉" } }</span>
                    </div>
                    <div class={classes!("fin-kpi-value", if net_profit >= 0.0 { "profit" } else { "expense" })}>
                        { format_baht(net_profit) }
                    </div>
                    <div class="fin-kpi-foot">
                        { render_delta_badge(net_profit, prev_profit, true) }
                        <span>{ format!("Margin {:.1}%", profit_margin) }</span>
                    </div>
                </div>

                <div class="fin-kpi-card visits">
                    <div class="fin-kpi-top">
                        <span class="fin-kpi-label">{ "จำนวนการรักษา" }</span>
                        <span class="fin-kpi-icon">{ "👥" }</span>
                    </div>
                    <div class="fin-kpi-value">{ format!("{} ครั้ง", total_visits) }</div>
                    <div class="fin-kpi-foot">
                        { render_delta_badge(total_visits as f64, prev_visits as f64, true) }
                        <span>{ format!("{} คน · เฉลี่ย {}", unique_patient_count, format_baht(avg_per_visit)) }</span>
                    </div>
                </div>
            </div>

            // Row 1: Cashflow Split Meter + Expense Category Donut
            <div class="fin-grid-2">
                <div class="fin-card">
                    <div class="fin-card-header">
                        <div>
                            <h3 class="fin-card-title">{ "⚖️ สมดุลรายรับ vs รายจ่าย" }</h3>
                            <p class="fin-card-subtitle">{ "สัดส่วนเงินคงเหลือเทียบกับรายรับของเดือนนี้" }</p>
                        </div>
                        <span class={classes!("fin-pill", if net_profit >= 0.0 { "green" } else { "red" })}>
                            { if net_profit >= 0.0 { format!("กำไร {:.0}%", meter_profit_pct) } else { "รายจ่ายเกินรายรับ".to_string() } }
                        </span>
                    </div>

                    { if total_revenue == 0.0 && total_expense == 0.0 {
                        html! {
                            <div class="fin-empty">
                                <span class="fin-empty-icon">{ "📭" }</span>
                                <span>{ "ยังไม่มีรายการรายรับ-รายจ่ายในเดือนนี้" }</span>
                            </div>
                        }
                    } else {
                        html! {
                            <>
                                <div class="fin-meter-track" role="img" aria-label="สัดส่วนรายจ่ายและกำไรสุทธิ">
                                    <div class="fin-meter-seg expense" style={format!("width: {:.1}%;", meter_exp_pct)} title={format!("รายจ่าย {:.1}%", meter_exp_pct)}></div>
                                    <div class="fin-meter-seg profit" style={format!("width: {:.1}%;", meter_profit_pct)} title={format!("กำไรสุทธิ {:.1}%", meter_profit_pct)}></div>
                                </div>

                                <div class="fin-ratio-list">
                                    <div class="fin-ratio-row">
                                        <span class="fin-ratio-left">
                                            <span class="fin-dot" style="background: #059669;"></span>
                                            { "รายรับทั้งหมด" }
                                        </span>
                                        <strong style="color: #047857;">{ format_baht(total_revenue) }</strong>
                                    </div>
                                    <div class="fin-ratio-row">
                                        <span class="fin-ratio-left">
                                            <span class="fin-dot" style="background: #dc2626;"></span>
                                            { format!("รายจ่ายทั้งหมด ({:.1}% ของรายรับ)", expense_ratio) }
                                        </span>
                                        <strong style="color: #b91c1c;">{ format_baht(total_expense) }</strong>
                                    </div>
                                    <div class="fin-ratio-row">
                                        <span class="fin-ratio-left">
                                            <span class="fin-dot" style={format!("background: {};", if net_profit >= 0.0 { "#0f766e" } else { "#b91c1c" })}></span>
                                            { if net_profit >= 0.0 { "คงเหลือสุทธิ (กำไร)" } else { "ส่วนต่างที่ขาดทุน" } }
                                        </span>
                                        <strong style={format!("color: {};", if net_profit >= 0.0 { "#0f766e" } else { "#b91c1c" })}>
                                            { format_baht(net_profit.abs()) }
                                        </strong>
                                    </div>
                                </div>
                            </>
                        }
                    }}
                </div>

                <div class="fin-card">
                    <div class="fin-card-header">
                        <div>
                            <h3 class="fin-card-title">{ "🥧 สัดส่วนค่าใช้จ่ายตามหมวดหมู่" }</h3>
                            <p class="fin-card-subtitle">{ "ดูว่าเงินออกไปกับหมวดไหนมากที่สุด" }</p>
                        </div>
                    </div>
                    { render_donut_section(&expense_slices, "รายจ่ายรวม", total_expense, "ยังไม่มีรายจ่ายในเดือนนี้") }
                </div>
            </div>

            // Row 2: 6-Month Comparison Chart (SVG Grouped Bar)
            <div class="fin-card">
                <div class="fin-card-header">
                    <div>
                        <h3 class="fin-card-title">{ "📆 แนวโน้มรายรับ-รายจ่าย 6 เดือนย้อนหลัง" }</h3>
                        <p class="fin-card-subtitle">{ "เปรียบเทียบรายรับ รายจ่าย และกำไรสุทธิรายเดือน" }</p>
                    </div>
                    <div class="fin-chart-legend">
                        <span class="fin-chart-legend-item">
                            <span class="fin-dot" style="background: #059669;"></span>
                            { "รายรับ" }
                        </span>
                        <span class="fin-chart-legend-item">
                            <span class="fin-dot" style="background: #ef4444;"></span>
                            { "รายจ่าย" }
                        </span>
                    </div>
                </div>
                { render_6month_svg(&trend_points, &selected_month) }
            </div>

            // Row 3: Daily Cashflow Chart (All days 1..N)
            <div class="fin-card">
                <div class="fin-card-header">
                    <div>
                        <h3 class="fin-card-title">{ "📈 กระแสเงินสดรายวันตลอดทั้งเดือน" }</h3>
                        <p class="fin-card-subtitle">{ format!("แสดงครบทั้ง {} วัน (แท่งเขียว = รายรับ, แท่งแดง = รายจ่าย)", num_days) }</p>
                    </div>
                    <div class="fin-pill-row">
                        <span class="fin-pill teal">{ format!("เปิดตรวจ {} วัน", active_days) }</span>
                        <span class="fin-pill green">{ format!("เฉลี่ยวันทำการ {}", format_baht(avg_active_day)) }</span>
                        { if let Some((peak_d, peak_v)) = peak_day_info {
                            html! { <span class="fin-pill">{ format!("สูงสุดวันที่ {} ({})", peak_d, format_baht(peak_v)) }</span> }
                        } else { html! {} }}
                    </div>
                </div>
                { render_daily_svg(&daily_rev, &daily_exp, &daily_vis) }
            </div>

            // Row 4: Revenue Source Mix + Top Diagnoses Bars
            <div class="fin-grid-2">
                <div class="fin-card">
                    <div class="fin-card-header">
                        <div>
                            <h3 class="fin-card-title">{ "💊 สัดส่วนแหล่งที่มาของรายรับ" }</h3>
                            <p class="fin-card-subtitle">{ "ประมาณการจากราคาขายยาในคลังเทียบกับยอดรวมที่เก็บจริง" }</p>
                        </div>
                    </div>
                    { render_donut_section(&revenue_mix_slices, "รายรับรวม", total_revenue, "ยังไม่มีรายรับในเดือนนี้") }
                </div>

                <div class="fin-card">
                    <div class="fin-card-header">
                        <div>
                            <h3 class="fin-card-title">{ "🏥 โรค/อาการที่พบบ่อย" }</h3>
                            <p class="fin-card-subtitle">{ "อันดับการวินิจฉัยในเดือนที่เลือก" }</p>
                        </div>
                        <span class="fin-pill teal">{ format!("ทั้งหมด {} รายการ", total_diag_count) }</span>
                    </div>
                    { if diag_sorted.is_empty() {
                        html! {
                            <div class="fin-empty">
                                <span class="fin-empty-icon">{ "🩺" }</span>
                                <span>{ "ยังไม่มีข้อมูลการวินิจฉัยในเดือนนี้" }</span>
                            </div>
                        }
                    } else {
                        let max_c = diag_sorted[0].1.max(1) as f64;
                        html! {
                            <div class="fin-hbar-list">
                                { for diag_sorted.iter().take(7).enumerate().map(|(i, (diag, count))| {
                                    let pct_bar = (*count as f64 / max_c) * 100.0;
                                    let share = if total_diag_count > 0 { (*count as f64 / total_diag_count as f64) * 100.0 } else { 0.0 };
                                    let color = DIAG_COLORS[i % DIAG_COLORS.len()];
                                    html! {
                                        <div class="fin-hbar-item">
                                            <div class="fin-hbar-head">
                                                <span class="fin-hbar-label" title={diag.clone()}>{ format!("{}. {}", i + 1, diag) }</span>
                                                <span class="fin-hbar-value">{ format!("{} ครั้ง ({:.0}%)", count, share) }</span>
                                            </div>
                                            <div class="fin-hbar-track">
                                                <div class="fin-hbar-fill" style={format!("width: {:.1}%; background: {};", pct_bar, color)}></div>
                                            </div>
                                        </div>
                                    }
                                })}
                            </div>
                        }
                    }}
                </div>
            </div>

            // Row 5: Weekday Pattern + Time-of-Day Pattern
            <div class="fin-grid-wide">
                <div class="fin-card">
                    <div class="fin-card-header">
                        <div>
                            <h3 class="fin-card-title">{ "🗓️ ความหนาแน่นตามวันในสัปดาห์" }</h3>
                            <p class="fin-card-subtitle">{ "ช่วยวางแผนสต็อกยาและวันพักผ่อน" }</p>
                        </div>
                    </div>
                    { render_weekday_svg(&weekday_labels, &weekday_visits, &weekday_rev) }
                </div>

                <div class="fin-card">
                    <div class="fin-card-header">
                        <div>
                            <h3 class="fin-card-title">{ "🕐 ช่วงเวลาที่มีผู้ป่วยมารับบริการ" }</h3>
                            <p class="fin-card-subtitle">{ "แบ่งตามเวลาที่บันทึกการรักษา" }</p>
                        </div>
                    </div>
                    { render_time_slots(slot_morning, slot_afternoon, slot_evening) }
                </div>
            </div>

            // Row 6: Unified Recent Transactions (Income & Expense)
            <div class="fin-card">
                <div class="fin-card-header">
                    <div>
                        <h3 class="fin-card-title">{ "🧾 ความเคลื่อนไหวรายรับ-รายจ่ายล่าสุด" }</h3>
                        <p class="fin-card-subtitle">{ "รวมทั้งรายการรักษาและค่าใช้จ่ายในเดือนที่เลือก (15 รายการล่าสุด)" }</p>
                    </div>
                    <yew_router::prelude::Link<crate::Route> to={crate::Route::Expenses} classes="btn btn-secondary btn-sm no-print">
                        { "➕ เพิ่มรายจ่าย" }
                    </yew_router::prelude::Link<crate::Route>>
                </div>

                { if tx_rows.is_empty() {
                    html! {
                        <div class="fin-empty">
                            <span class="fin-empty-icon">{ "🧾" }</span>
                            <span>{ "ยังไม่มีความเคลื่อนไหวทางการเงินในเดือนนี้" }</span>
                        </div>
                    }
                } else {
                    html! {
                        <div style="overflow-x: auto;">
                            <table class="data-table">
                                <thead>
                                    <tr>
                                        <th>{ "วันที่" }</th>
                                        <th>{ "ประเภท" }</th>
                                        <th>{ "รายการ / ผู้ป่วย" }</th>
                                        <th>{ "รายละเอียด" }</th>
                                        <th class="text-right">{ "จำนวนเงิน" }</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    { for tx_rows.iter().take(15).map(|tx| {
                                        html! {
                                            <tr>
                                                <td class="font-mono" style="white-space: nowrap;">
                                                    { tx.timestamp.format("%d/%m %H:%M").to_string() }
                                                </td>
                                                <td>
                                                    <span class={classes!("fin-tx-type", if tx.is_income { "in" } else { "out" })}>
                                                        { if tx.is_income { "▲ " } else { "▼ " } }
                                                        { &tx.tag }
                                                    </span>
                                                </td>
                                                <td class="font-semibold">{ &tx.title }</td>
                                                <td class="text-muted">{ if tx.detail.is_empty() { "-" } else { &tx.detail } }</td>
                                                <td class="text-right font-bold" style={format!("color: {}; white-space: nowrap;", if tx.is_income { "#047857" } else { "#b91c1c" })}>
                                                    { format!("{}{}", if tx.is_income { "+" } else { "-" }, format_baht(tx.amount)) }
                                                </td>
                                            </tr>
                                        }
                                    })}
                                </tbody>
                            </table>
                        </div>
                    }
                }}
            </div>
        </div>
    }
}

fn render_delta_badge(current: f64, previous: f64, higher_is_good: bool) -> Html {
    if previous == 0.0 && current == 0.0 {
        return html! { <span class="fin-delta neutral">{ "คงที่" }</span> };
    }
    if previous <= 0.0 {
        return html! { <span class={classes!("fin-delta", if higher_is_good { "up-good" } else { "up-bad" })}>{ "ใหม่" }</span> };
    }
    let pct = ((current - previous) / previous.abs()) * 100.0;
    let is_up = pct >= 0.0;
    let class = match (is_up, higher_is_good) {
        (true, true) => "up-good",
        (false, true) => "down-bad",
        (true, false) => "up-bad",
        (false, false) => "down-good",
    };
    let arrow = if is_up { "▲" } else { "▼" };
    html! {
        <span class={classes!("fin-delta", class)}>
            { format!("{} {:.0}%", arrow, pct.abs()) }
        </span>
    }
}

fn render_donut_section(slices: &[DonutSlice], center_label: &str, total: f64, empty_msg: &str) -> Html {
    if slices.is_empty() || total <= 0.0 {
        return html! {
            <div class="fin-empty">
                <span class="fin-empty-icon">{ "🥧" }</span>
                <span>{ empty_msg }</span>
            </div>
        };
    }

    let radius = 68.0_f64;
    let circumference = 2.0 * std::f64::consts::PI * radius;
    let mut offset = 0.0_f64;

    html! {
        <div class="fin-donut-layout">
            <div class="fin-donut-wrap">
                <svg viewBox="0 0 180 180">
                    <circle cx="90" cy="90" r={radius.to_string()} fill="none" stroke="#eef2f6" stroke-width="26" />
                    { for slices.iter().map(|s| {
                        let frac = (s.value / total).clamp(0.0, 1.0);
                        let seg_len = frac * circumference;
                        let dash_array = format!("{:.2} {:.2}", seg_len, circumference);
                        let dash_offset = format!("{:.2}", -offset);
                        offset += seg_len;
                        html! {
                            <circle
                                cx="90" cy="90" r={radius.to_string()}
                                fill="none"
                                stroke={s.color.clone()}
                                stroke-width="26"
                                stroke-dasharray={dash_array}
                                stroke-dashoffset={dash_offset}
                                transform="rotate(-90 90 90)"
                            >
                                <title>{ format!("{}: {} ({:.1}%)", s.label, format_baht(s.value), frac * 100.0) }</title>
                            </circle>
                        }
                    })}
                    <text x="90" y="84" text-anchor="middle" font-size="12" fill="#64748b" font-weight="600">
                        { center_label }
                    </text>
                    <text x="90" y="106" text-anchor="middle" font-size="17" fill="#0f172a" font-weight="700">
                        { format_baht_compact(total) }
                    </text>
                </svg>
            </div>

            <div class="fin-legend-list">
                { for slices.iter().map(|s| {
                    let pct = (s.value / total) * 100.0;
                    html! {
                        <div class="fin-legend-item">
                            <div class="fin-legend-head">
                                <span class="fin-legend-name">
                                    <span class="fin-dot" style={format!("background: {};", s.color)}></span>
                                    <span>{ &s.label }</span>
                                </span>
                                <span class="fin-legend-amount">{ format!("{} ({:.0}%)", format_baht(s.value), pct) }</span>
                            </div>
                            <div class="fin-bar-track">
                                <div class="fin-bar-fill" style={format!("width: {:.1}%; background: {};", pct, s.color)}></div>
                            </div>
                        </div>
                    }
                })}
            </div>
        </div>
    }
}

fn render_6month_svg(points: &[MonthPoint], selected_ym: &str) -> Html {
    let max_val = points
        .iter()
        .flat_map(|p| [p.revenue, p.expense])
        .fold(0.0_f64, f64::max);
    if max_val <= 0.0 {
        return html! {
            <div class="fin-empty">
                <span class="fin-empty-icon">{ "📊" }</span>
                <span>{ "ยังไม่มีข้อมูลย้อนหลัง 6 เดือน" }</span>
            </div>
        };
    }

    let w = 780.0_f64;
    let h = 230.0_f64;
    let pad_top = 26.0_f64;
    let pad_bottom = 52.0_f64;
    let pad_x = 40.0_f64;
    let chart_h = h - pad_top - pad_bottom;
    let group_w = (w - pad_x * 2.0) / points.len() as f64;
    let bar_w = (group_w * 0.28).clamp(16.0, 34.0);

    html! {
        <div class="fin-svg-wrap">
            <svg viewBox={format!("0 0 {} {}", w, h)}>
                // Horizontal grid lines
                { for (0..=3).map(|i| {
                    let y = pad_top + chart_h * (i as f64 / 3.0);
                    let val = max_val * (1.0 - i as f64 / 3.0);
                    html! {
                        <>
                            <line x1={pad_x.to_string()} y1={y.to_string()} x2={(w - pad_x).to_string()} y2={y.to_string()} stroke="#e2e8f0" stroke-dasharray={if i == 3 { "" } else { "4 4" }} />
                            <text x={(pad_x - 6.0).to_string()} y={(y + 4.0).to_string()} text-anchor="end" font-size="10" fill="#94a3b8">
                                { format_baht_short(val) }
                            </text>
                        </>
                    }
                })}

                // Month bar groups
                { for points.iter().enumerate().map(|(i, p)| {
                    let cx = pad_x + group_w * (i as f64 + 0.5);
                    let rev_h = (p.revenue / max_val) * chart_h;
                    let exp_h = (p.expense / max_val) * chart_h;
                    let rev_y = pad_top + chart_h - rev_h;
                    let exp_y = pad_top + chart_h - exp_h;
                    let net = p.revenue - p.expense;
                    let is_sel = p.ym == selected_ym;

                    html! {
                        <>
                            { if is_sel {
                                html! {
                                    <rect x={(cx - group_w * 0.44).to_string()} y={(pad_top - 6.0).to_string()} width={(group_w * 0.88).to_string()} height={(chart_h + 10.0).to_string()} rx="10" fill="#e6f4f2" opacity="0.65" />
                                }
                            } else { html! {} }}

                            <rect x={(cx - bar_w - 3.0).to_string()} y={rev_y.to_string()} width={bar_w.to_string()} height={rev_h.max(0.0).to_string()} rx="5" fill="#059669">
                                <title>{ format!("{}: รายรับ {} ({} ครั้ง)", p.label, format_baht(p.revenue), p.visits) }</title>
                            </rect>
                            <rect x={(cx + 3.0).to_string()} y={exp_y.to_string()} width={bar_w.to_string()} height={exp_h.max(0.0).to_string()} rx="5" fill="#ef4444">
                                <title>{ format!("{}: รายจ่าย {}", p.label, format_baht(p.expense)) }</title>
                            </rect>

                            { if p.revenue > 0.0 {
                                html! {
                                    <text x={(cx - bar_w * 0.5 - 3.0).to_string()} y={(rev_y - 5.0).to_string()} text-anchor="middle" font-size="10" fill="#047857" font-weight="700">
                                        { format_baht_short(p.revenue) }
                                    </text>
                                }
                            } else { html! {} }}

                            <text x={cx.to_string()} y={(pad_top + chart_h + 20.0).to_string()} text-anchor="middle" font-size="13" fill={if is_sel { "#0f766e" } else { "#334155" }} font-weight={if is_sel { "700" } else { "600" }}>
                                { &p.label }
                            </text>
                            <text x={cx.to_string()} y={(pad_top + chart_h + 38.0).to_string()} text-anchor="middle" font-size="11" fill={if net >= 0.0 { "#047857" } else { "#b91c1c" }} font-weight="600">
                                { format!("{}{}", if net >= 0.0 { "+" } else { "-" }, format_baht_short(net.abs())) }
                            </text>
                        </>
                    }
                })}
            </svg>
        </div>
    }
}

fn render_daily_svg(daily_rev: &[f64], daily_exp: &[f64], daily_vis: &[u32]) -> Html {
    let max_val = daily_rev
        .iter()
        .chain(daily_exp.iter())
        .cloned()
        .fold(0.0_f64, f64::max);
    if max_val <= 0.0 {
        return html! {
            <div class="fin-empty">
                <span class="fin-empty-icon">{ "📅" }</span>
                <span>{ "ยังไม่มีรายการรายวันในเดือนนี้" }</span>
            </div>
        };
    }

    let n = daily_rev.len();
    let w = 840.0_f64;
    let h = 210.0_f64;
    let pad_top = 20.0_f64;
    let pad_bottom = 32.0_f64;
    let pad_x = 38.0_f64;
    let chart_h = h - pad_top - pad_bottom;
    let slot_w = (w - pad_x * 2.0) / n as f64;
    let bar_w = (slot_w * 0.38).clamp(5.0, 12.0);

    html! {
        <div class="fin-svg-wrap">
            <svg viewBox={format!("0 0 {} {}", w, h)}>
                { for (0..=2).map(|i| {
                    let y = pad_top + chart_h * (i as f64 / 2.0);
                    let val = max_val * (1.0 - i as f64 / 2.0);
                    html! {
                        <>
                            <line x1={pad_x.to_string()} y1={y.to_string()} x2={(w - pad_x).to_string()} y2={y.to_string()} stroke="#e2e8f0" stroke-dasharray={if i == 2 { "" } else { "4 4" }} />
                            <text x={(pad_x - 6.0).to_string()} y={(y + 4.0).to_string()} text-anchor="end" font-size="10" fill="#94a3b8">
                                { format_baht_short(val) }
                            </text>
                        </>
                    }
                })}

                { for (0..n).map(|i| {
                    let cx = pad_x + slot_w * (i as f64 + 0.5);
                    let rev = daily_rev[i];
                    let exp = daily_exp[i];
                    let vis = daily_vis[i];
                    let rev_h = (rev / max_val) * chart_h;
                    let exp_h = (exp / max_val) * chart_h;
                    let show_label = i == 0 || (i + 1) % 2 == 1 || i == n - 1;

                    html! {
                        <>
                            { if rev > 0.0 {
                                html! {
                                    <rect x={(cx - bar_w - 0.5).to_string()} y={(pad_top + chart_h - rev_h).to_string()} width={bar_w.to_string()} height={rev_h.max(3.0).to_string()} rx="2" fill="#0f766e">
                                        <title>{ format!("วันที่ {}: รายรับ {} ({} ครั้ง)", i + 1, format_baht(rev), vis) }</title>
                                    </rect>
                                }
                            } else { html! {} }}

                            { if exp > 0.0 {
                                html! {
                                    <rect x={(cx + 0.5).to_string()} y={(pad_top + chart_h - exp_h).to_string()} width={bar_w.to_string()} height={exp_h.max(3.0).to_string()} rx="2" fill="#ef4444">
                                        <title>{ format!("วันที่ {}: รายจ่าย {}", i + 1, format_baht(exp)) }</title>
                                    </rect>
                                }
                            } else { html! {} }}

                            { if show_label {
                                html! {
                                    <text x={cx.to_string()} y={(pad_top + chart_h + 18.0).to_string()} text-anchor="middle" font-size="10" fill="#64748b">
                                        { format!("{}", i + 1) }
                                    </text>
                                }
                            } else { html! {} }}
                        </>
                    }
                })}
            </svg>
        </div>
    }
}

fn render_weekday_svg(labels: &[&str; 7], visits: &[u32; 7], revenues: &[f64; 7]) -> Html {
    let max_v = *visits.iter().max().unwrap_or(&0);
    if max_v == 0 {
        return html! {
            <div class="fin-empty">
                <span class="fin-empty-icon">{ "🗓️" }</span>
                <span>{ "ยังไม่มีข้อมูลผู้ป่วยรายวันในสัปดาห์" }</span>
            </div>
        };
    }

    let w = 480.0_f64;
    let h = 190.0_f64;
    let pad_top = 24.0_f64;
    let pad_bottom = 42.0_f64;
    let pad_x = 18.0_f64;
    let chart_h = h - pad_top - pad_bottom;
    let slot_w = (w - pad_x * 2.0) / 7.0;
    let bar_w = 34.0_f64;

    html! {
        <div class="fin-svg-wrap">
            <svg viewBox={format!("0 0 {} {}", w, h)}>
                <line x1={pad_x.to_string()} y1={(pad_top + chart_h).to_string()} x2={(w - pad_x).to_string()} y2={(pad_top + chart_h).to_string()} stroke="#cbd5e1" />
                { for (0..7).map(|i| {
                    let cx = pad_x + slot_w * (i as f64 + 0.5);
                    let bh = (visits[i] as f64 / max_v as f64) * chart_h;
                    let is_peak = visits[i] == max_v;
                    html! {
                        <>
                            <rect
                                x={(cx - bar_w / 2.0).to_string()}
                                y={(pad_top + chart_h - bh).to_string()}
                                width={bar_w.to_string()}
                                height={bh.max(0.0).to_string()}
                                rx="6"
                                fill={if is_peak { "#0f766e" } else { "#5eead4" }}
                            >
                                <title>{ format!("วัน{}: {} ครั้ง ({})", labels[i], visits[i], format_baht(revenues[i])) }</title>
                            </rect>
                            { if visits[i] > 0 {
                                html! {
                                    <text x={cx.to_string()} y={(pad_top + chart_h - bh - 5.0).to_string()} text-anchor="middle" font-size="11" fill="#0f172a" font-weight="700">
                                        { format!("{}", visits[i]) }
                                    </text>
                                }
                            } else { html! {} }}
                            <text x={cx.to_string()} y={(pad_top + chart_h + 18.0).to_string()} text-anchor="middle" font-size="13" fill="#334155" font-weight="600">
                                { labels[i] }
                            </text>
                            <text x={cx.to_string()} y={(pad_top + chart_h + 33.0).to_string()} text-anchor="middle" font-size="10" fill="#64748b">
                                { format_baht_short(revenues[i]) }
                            </text>
                        </>
                    }
                })}
            </svg>
        </div>
    }
}

fn render_time_slots(morning: u32, afternoon: u32, evening: u32) -> Html {
    let total = morning + afternoon + evening;
    if total == 0 {
        return html! {
            <div class="fin-empty">
                <span class="fin-empty-icon">{ "🕐" }</span>
                <span>{ "ยังไม่มีข้อมูลช่วงเวลาในเดือนนี้" }</span>
            </div>
        };
    }
    let slots = [
        ("🌅 ช่วงเช้า (05:00–11:59)", morning, "#0d9488"),
        ("☀️ ช่วงบ่าย (12:00–16:59)", afternoon, "#2563eb"),
        ("🌆 ช่วงเย็น/ค่ำ (17:00–04:59)", evening, "#7c3aed"),
    ];
    html! {
        <div class="fin-hbar-list" style="margin-top: 0.5rem;">
            { for slots.iter().map(|(label, count, color)| {
                let pct = (*count as f64 / total as f64) * 100.0;
                html! {
                    <div class="fin-hbar-item">
                        <div class="fin-hbar-head">
                            <span class="fin-hbar-label">{ *label }</span>
                            <span class="fin-hbar-value" style={format!("color: {};", color)}>
                                { format!("{} ครั้ง ({:.0}%)", count, pct) }
                            </span>
                        </div>
                        <div class="fin-hbar-track" style="height: 16px;">
                            <div class="fin-hbar-fill" style={format!("width: {:.1}%; background: {};", pct, color)}></div>
                        </div>
                    </div>
                }
            })}
        </div>
    }
}

fn estimate_revenue_mix(records: &[&TreatmentRecord], drugs: &[DrugItem]) -> (f64, f64) {
    let mut drug_total = 0.0_f64;
    let mut service_total = 0.0_f64;

    for r in records {
        let price = sanitize_positive(r.price);
        let mut rx_est = 0.0_f64;
        for rx in &r.prescriptions {
            let qty: f64 = rx
                .amount
                .trim()
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect::<String>()
                .parse()
                .unwrap_or(0.0);
            if qty > 0.0 {
                if let Some(d) = drugs.iter().find(|d| d.name.trim() == rx.name.trim()) {
                    rx_est += sanitize_positive(d.sell_price) * qty;
                }
            }
        }
        let clamped_drug = rx_est.min(price);
        drug_total += clamped_drug;
        service_total += (price - clamped_drug).max(0.0);
    }

    (drug_total, service_total)
}

fn sanitize_positive(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 { v } else { 0.0 }
}

fn parse_ym(ym: &str) -> (i32, u32) {
    let mut parts = ym.split('-');
    let now = Local::now();
    let y = parts.next().and_then(|s| s.parse().ok()).unwrap_or_else(|| now.year());
    let m = parts.next().and_then(|s| s.parse().ok()).unwrap_or_else(|| now.month()).clamp(1, 12);
    (y, m)
}

fn prev_ym(year: i32, month: u32) -> (i32, u32) {
    if month <= 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

fn subtract_months(year: i32, month: u32, offset: u32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) - offset as i32;
    let y = total.div_euclid(12);
    let m = total.rem_euclid(12) as u32 + 1;
    (y, m)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let first_next = NaiveDate::from_ymd_opt(ny, nm, 1);
    let first_curr = NaiveDate::from_ymd_opt(year, month, 1);
    match (first_curr, first_next) {
        (Some(c), Some(n)) => (n - c).num_days().max(28) as u32,
        _ => 30,
    }
}

fn format_baht(val: f64) -> String {
    let rounded = val.round() as i64;
    let abs = rounded.abs().to_string();
    let mut out = String::new();
    for (i, ch) in abs.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if rounded < 0 {
        format!("-฿{}", formatted)
    } else {
        format!("฿{}", formatted)
    }
}

fn format_baht_short(val: f64) -> String {
    let a = val.abs();
    if a >= 1_000_000.0 {
        format!("{:.1}M", val / 1_000_000.0)
    } else if a >= 1_000.0 {
        format!("{:.1}k", val / 1_000.0)
    } else {
        format!("{:.0}", val)
    }
}

fn format_baht_compact(val: f64) -> String {
    let a = val.abs();
    if a >= 1_000_000.0 {
        format!("฿{:.2}M", val / 1_000_000.0)
    } else {
        format_baht(val)
    }
}

fn format_month_short(month: u32) -> String {
    match month {
        1 => "ม.ค.",
        2 => "ก.พ.",
        3 => "มี.ค.",
        4 => "เม.ย.",
        5 => "พ.ค.",
        6 => "มิ.ย.",
        7 => "ก.ค.",
        8 => "ส.ค.",
        9 => "ก.ย.",
        10 => "ต.ค.",
        11 => "พ.ย.",
        12 => "ธ.ค.",
        _ => "-",
    }
    .to_string()
}

fn format_month_thai(ym: &str) -> String {
    let (year, month) = parse_ym(ym);
    let thai_year = year + 543;
    let month_name = match month {
        1 => "มกราคม",
        2 => "กุมภาพันธ์",
        3 => "มีนาคม",
        4 => "เมษายน",
        5 => "พฤษภาคม",
        6 => "มิถุนายน",
        7 => "กรกฎาคม",
        8 => "สิงหาคม",
        9 => "กันยายน",
        10 => "ตุลาคม",
        11 => "พฤศจิกายน",
        12 => "ธันวาคม",
        _ => "ไม่ทราบ",
    };
    format!("{} {}", month_name, thai_year)
}
