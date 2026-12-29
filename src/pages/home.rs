use yew::prelude::*;
use yew_router::prelude::Link;
use chrono::prelude::*;
use web_sys::HtmlInputElement;
use crate::Route;
use crate::models::Patient;
use crate::store::Store;
use crate::pages::{Register, Treatment, History, EditPatient};

const PAGE_SIZE: usize = 15;

#[derive(Clone, PartialEq)]
enum WorkspaceMode {
    Overview,
    RegisterNew,
    PatientTreat,
    PatientHistory,
    PatientEdit,
}

fn format_thai_date() -> String {
    let now = Local::now();
    let thai_days = ["อาทิตย์", "จันทร์", "อังคาร", "พุธ", "พฤหัสบดี", "ศุกร์", "เสาร์"];
    let thai_months = [
        "", "มกราคม", "กุมภาพันธ์", "มีนาคม", "เมษายน", "พฤษภาคม", "มิถุนายน",
        "กรกฎาคม", "สิงหาคม", "กันยายน", "ตุลาคม", "พฤศจิกายน", "ธันวาคม",
    ];

    let day_name = thai_days[now.weekday().num_days_from_sunday() as usize];
    let day = now.day();
    let month = thai_months[now.month() as usize];
    let year = now.year() + 543;

    format!("วัน{}ที่ {} {} พ.ศ. {}", day_name, day, month, year)
}

fn has_allergy(patient: &Patient) -> bool {
    let a = patient.drug_allergy.trim();
    !a.is_empty() && a.to_lowercase() != "none" && a != "ไม่มี"
}

fn clean_money(v: f64) -> f64 {
    if !v.is_finite() || v <= 0.0 {
        0.0
    } else {
        v
    }
}

#[function_component(Home)]
pub fn home() -> Html {
    let refresh_tick = use_state(|| 0u32);
    let search_term = use_state(String::new);
    let current_page = use_state(|| 0usize);
    let selected_id = use_state(|| Option::<String>::None);
    let mode = use_state(|| WorkspaceMode::Overview);

    let _tick = *refresh_tick;
    let patients = Store::get_patients();
    let records = Store::get_records();
    let low_stock_drugs = Store::get_low_stock_drugs();
    let expiring_drugs = Store::get_expiring_drugs();
    let today_appointments = Store::get_today_appointments();
    let settings = Store::get_settings();

    let now = Local::now();
    let current_month = now.month();
    let current_year = now.year();
    let today_date = now.date_naive();

    let monthly_revenue = clean_money(Store::get_monthly_revenue(current_year, current_month));
    let monthly_records_count = Store::get_monthly_patient_count(current_year, current_month);
    let today_revenue = clean_money(Store::get_today_revenue());
    let today_patients_count = Store::get_today_patient_count();
    let avg_month = if monthly_records_count > 0 {
        clean_money(monthly_revenue / monthly_records_count as f64)
    } else {
        0.0
    };

    let thai_months = [
        "", "ม.ค.", "ก.พ.", "มี.ค.", "เม.ย.", "พ.ค.", "มิ.ย.",
        "ก.ค.", "ส.ค.", "ก.ย.", "ต.ค.", "พ.ย.", "ธ.ค.",
    ];
    let month_short = thai_months[current_month as usize];
    let current_date = format_thai_date();

    // Filter patients (same accurate rules as search.rs)
    let mut filtered_patients: Vec<Patient> = patients
        .iter()
        .filter(|p| {
            let term = search_term.trim().to_lowercase();
            if term.is_empty() {
                return true;
            }
            let is_numeric_query = term
                .chars()
                .all(|c| c.is_ascii_digit() || c == '-' || c == ' ' || c == '+' || c == '(' || c == ')');
            let digits_term: String = if is_numeric_query {
                term.chars().filter(|c| c.is_ascii_digit()).collect()
            } else {
                String::new()
            };
            let phone_digits: String = p.phone.chars().filter(|c| c.is_ascii_digit()).collect();
            let cid_digits: String = p.citizen_id.chars().filter(|c| c.is_ascii_digit()).collect();
            let full_name = format!("{} {}", p.first_name, p.last_name).to_lowercase();
            let titled_full_name = format!("{}{} {}", p.title, p.first_name, p.last_name).to_lowercase();

            p.hn.to_lowercase().contains(&term)
                || p.first_name.to_lowercase().contains(&term)
                || p.last_name.to_lowercase().contains(&term)
                || full_name.contains(&term)
                || titled_full_name.contains(&term)
                || p.citizen_id.contains(&term)
                || p.phone.contains(&term)
                || (!digits_term.is_empty()
                    && (phone_digits.contains(&digits_term) || cid_digits.contains(&digits_term)))
        })
        .cloned()
        .collect();

    // Most recently added patients first for fast daily access
    filtered_patients.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    let total_filtered = filtered_patients.len();
    let total_pages = if total_filtered == 0 {
        1
    } else {
        (total_filtered + PAGE_SIZE - 1) / PAGE_SIZE
    };
    let page = (*current_page).min(total_pages.saturating_sub(1));
    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(total_filtered);
    let page_items = &filtered_patients[start..end];

    let selected_patient = selected_id
        .as_ref()
        .and_then(|id| patients.iter().find(|p| &p.id == id).cloned());

    // Today's recent treatments (most recent first)
    let mut today_records: Vec<_> = records
        .iter()
        .filter(|r| r.date.with_timezone(&Local).date_naive() == today_date)
        .cloned()
        .collect();
    today_records.sort_by(|a, b| b.date.cmp(&a.date));

    // Callbacks
    let bump_refresh = {
        let refresh_tick = refresh_tick.clone();
        Callback::from(move |_: ()| {
            refresh_tick.set(refresh_tick.wrapping_add(1));
        })
    };

    let on_search = {
        let search_term = search_term.clone();
        let current_page = current_page.clone();
        Callback::from(move |e: InputEvent| {
            let input: HtmlInputElement = e.target_unchecked_into();
            search_term.set(input.value());
            current_page.set(0);
        })
    };

    let on_open_register = {
        let selected_id = selected_id.clone();
        let mode = mode.clone();
        Callback::from(move |_: MouseEvent| {
            selected_id.set(None);
            mode.set(WorkspaceMode::RegisterNew);
        })
    };

    let on_back_overview = {
        let selected_id = selected_id.clone();
        let mode = mode.clone();
        Callback::from(move |_: MouseEvent| {
            selected_id.set(None);
            mode.set(WorkspaceMode::Overview);
        })
    };

    let on_patient_registered = {
        let selected_id = selected_id.clone();
        let mode = mode.clone();
        let search_term = search_term.clone();
        let current_page = current_page.clone();
        let bump_refresh = bump_refresh.clone();
        Callback::from(move |new_id: String| {
            search_term.set(String::new());
            current_page.set(0);
            selected_id.set(Some(new_id));
            mode.set(WorkspaceMode::PatientTreat);
            bump_refresh.emit(());
        })
    };

    let on_treatment_saved = {
        let mode = mode.clone();
        let bump_refresh = bump_refresh.clone();
        Callback::from(move |_: ()| {
            mode.set(WorkspaceMode::PatientHistory);
            bump_refresh.emit(());
        })
    };

    let on_patient_edited = {
        let mode = mode.clone();
        let bump_refresh = bump_refresh.clone();
        Callback::from(move |_: ()| {
            mode.set(WorkspaceMode::PatientHistory);
            bump_refresh.emit(());
        })
    };

    let on_patient_deleted = {
        let selected_id = selected_id.clone();
        let mode = mode.clone();
        let bump_refresh = bump_refresh.clone();
        Callback::from(move |_: ()| {
            selected_id.set(None);
            mode.set(WorkspaceMode::Overview);
            bump_refresh.emit(());
        })
    };

    let on_prev_page = {
        let current_page = current_page.clone();
        Callback::from(move |_| {
            if *current_page > 0 {
                current_page.set(*current_page - 1);
            }
        })
    };

    let on_next_page = {
        let current_page = current_page.clone();
        Callback::from(move |_| {
            if *current_page + 1 < total_pages {
                current_page.set(*current_page + 1);
            }
        })
    };

    html! {
        <div class="workspace">
            // Top Greeting + Date Bar
            <div class="workspace-header">
                <div>
                    <h1 class="workspace-title">{ &settings.clinic_name }</h1>
                    <p class="workspace-subtitle">{ current_date }</p>
                </div>
                <div class="workspace-header-actions">
                    <Link<Route> to={Route::Appointments} classes="btn btn-secondary">
                        { format!("🗓️ จัดการนัดหมาย ({})", today_appointments.len()) }
                    </Link<Route>>
                    <button type="button" class="btn btn-primary btn-lg" onclick={on_open_register}>
                        { "+ ลงทะเบียนคนไข้ใหม่" }
                    </button>
                </div>
            </div>

            // Compact Today Summary Strip
            <div class="kpi-strip">
                <div class="kpi-card">
                    <div class="kpi-icon teal">{ "👤" }</div>
                    <div class="kpi-body">
                        <div class="kpi-value">{ today_patients_count }</div>
                        <div class="kpi-label">{ "ผู้ป่วยวันนี้" }</div>
                    </div>
                </div>
                <div class="kpi-card">
                    <div class="kpi-icon green">{ "💵" }</div>
                    <div class="kpi-body">
                        <div class="kpi-value">{ format!("฿{:.0}", today_revenue) }</div>
                        <div class="kpi-label">{ "รายได้วันนี้" }</div>
                    </div>
                </div>
                <div class="kpi-card">
                    <div class="kpi-icon slate">{ "📈" }</div>
                    <div class="kpi-body">
                        <div class="kpi-value">{ format!("฿{:.0}", monthly_revenue) }</div>
                        <div class="kpi-label">{ format!("เดือน {} (เฉลี่ย ฿{:.0})", month_short, avg_month) }</div>
                    </div>
                </div>
                <div class="kpi-card">
                    <div class="kpi-icon blue">{ "👥" }</div>
                    <div class="kpi-body">
                        <div class="kpi-value">{ patients.len() }</div>
                        <div class="kpi-label">{ "ผู้ป่วยในระบบ" }</div>
                    </div>
                </div>
            </div>

            // Single-Page Master-Detail Workspace
            <div class="workspace-grid">
                // LEFT: Search & Patient List
                <section class="workspace-panel patient-pane" aria-label="ค้นหาและรายชื่อผู้ป่วย">
                    <div class="pane-header">
                        <h2 class="pane-title">{ "🔍 ค้นหาผู้ป่วย" }</h2>
                        <span class="pane-count">
                            { if search_term.trim().is_empty() {
                                format!("{} คน", patients.len())
                            } else {
                                format!("พบ {} คน", total_filtered)
                            }}
                        </span>
                    </div>

                    <div class="search-input-wrap mb-4">
                        <span class="search-input-icon">{ "🔍" }</span>
                        <input
                            type="search"
                            value={(*search_term).clone()}
                            placeholder="ค้นหาชื่อ, HN, เบอร์โทร, บัตร..."
                            oninput={on_search}
                        />
                    </div>

                    { if filtered_patients.is_empty() {
                        html! {
                            <div class="empty-state-compact">
                                <div class="empty-state-compact-icon">{ "👥" }</div>
                                <p class="font-semibold">{ "ไม่พบรายชื่อผู้ป่วย" }</p>
                                <p class="text-muted">
                                    { if patients.is_empty() {
                                        "ยังไม่มีข้อมูลผู้ป่วย กดปุ่ม \"ลงทะเบียนคนไข้ใหม่\" ด้านบนได้เลย"
                                    } else {
                                        "ลองเปลี่ยนคำค้นหา หรือกดลงทะเบียนคนไข้ใหม่"
                                    }}
                                </p>
                            </div>
                        }
                    } else {
                        html! {
                            <>
                                <div class="patient-list">
                                    { for page_items.iter().map(|p| {
                                        let pid = p.id.clone();
                                        let is_selected = selected_id.as_deref() == Some(pid.as_str());
                                        let allergy = has_allergy(p);
                                        let on_select = {
                                            let selected_id = selected_id.clone();
                                            let mode = mode.clone();
                                            let pid = pid.clone();
                                            move |_| {
                                                selected_id.set(Some(pid.clone()));
                                                mode.set(WorkspaceMode::PatientTreat);
                                            }
                                        };
                                        let row_class = if is_selected {
                                            "patient-list-item active"
                                        } else {
                                            "patient-list-item"
                                        };

                                        html! {
                                            <button type="button" key={p.id.clone()} class={row_class} onclick={on_select}>
                                                <div class="patient-list-main">
                                                    <div class="patient-list-name">
                                                        { format!("{}{} {}", p.title, p.first_name, p.last_name) }
                                                    </div>
                                                    <div class="patient-list-meta">
                                                        <span class="hn-chip">{ &p.hn }</span>
                                                        { if !p.phone.is_empty() {
                                                            html! { <span>{ format!("📞 {}", p.phone) }</span> }
                                                        } else { html! {} }}
                                                        { if let Some(a) = p.age {
                                                            html! { <span>{ format!("{} ปี", a) }</span> }
                                                        } else { html! {} }}
                                                    </div>
                                                </div>
                                                { if allergy {
                                                    html! { <span class="badge badge-error">{ "⚠️ แพ้ยา" }</span> }
                                                } else {
                                                    html! { <span class="patient-list-arrow">{ "›" }</span> }
                                                }}
                                            </button>
                                        }
                                    })}
                                </div>

                                { if total_pages > 1 {
                                    html! {
                                        <div class="pane-pagination">
                                            <button type="button" class="btn btn-secondary btn-sm" disabled={page == 0} onclick={on_prev_page}>
                                                { "← ก่อนหน้า" }
                                            </button>
                                            <span class="text-muted">
                                                { format!("หน้า {} / {}", page + 1, total_pages) }
                                            </span>
                                            <button type="button" class="btn btn-secondary btn-sm" disabled={page + 1 >= total_pages} onclick={on_next_page}>
                                                { "ถัดไป →" }
                                            </button>
                                        </div>
                                    }
                                } else { html! {} }}
                            </>
                        }
                    }}
                </section>

                // RIGHT: Active Action Pane (Overview / Register / Treat / History / Edit)
                <section class="workspace-panel action-pane" aria-label="พื้นที่ทำงานผู้ป่วย">
                    { match (&*mode, &selected_patient) {
                        (WorkspaceMode::RegisterNew, _) => html! {
                            <div>
                                <div class="pane-header mb-4">
                                    <div>
                                        <h2 class="pane-title">{ "➕ ลงทะเบียนคนไข้ใหม่" }</h2>
                                        <p class="text-muted">{ "บันทึกแล้วระบบจะเปิดหน้าตรวจรักษาให้ทันที" }</p>
                                    </div>
                                    <button type="button" class="btn btn-ghost btn-sm" onclick={on_back_overview.clone()}>
                                        { "✕ ปิด" }
                                    </button>
                                </div>
                                <Register
                                    embedded={true}
                                    on_saved={Some(on_patient_registered)}
                                    on_cancel={Some({
                                        let selected_id = selected_id.clone();
                                        let mode = mode.clone();
                                        Callback::from(move |_| {
                                            selected_id.set(None);
                                            mode.set(WorkspaceMode::Overview);
                                        })
                                    })}
                                />
                            </div>
                        },
                        (_, Some(p)) => {
                            let pid = p.id.clone();
                            let allergy = has_allergy(p);
                            let treat_active = matches!(*mode, WorkspaceMode::PatientTreat);
                            let hist_active = matches!(*mode, WorkspaceMode::PatientHistory);
                            let edit_active = matches!(*mode, WorkspaceMode::PatientEdit);

                            html! {
                                <div>
                                    // Clear Patient Banner
                                    <div class="selected-patient-banner">
                                        <div class="selected-patient-info">
                                            <div class="selected-patient-top">
                                                <h2 class="selected-patient-name">
                                                    { format!("{}{} {}", p.title, p.first_name, p.last_name) }
                                                </h2>
                                                <span class="hn-chip large">{ format!("HN: {}", p.hn) }</span>
                                            </div>
                                            <div class="selected-patient-meta">
                                                { if let Some(a) = p.age {
                                                    html! { <span>{ format!("อายุ {} ปี", a) }</span> }
                                                } else { html! {} }}
                                                <span>{ format!("กรุ๊ปเลือด: {}", p.blood_group) }</span>
                                                { if !p.phone.is_empty() {
                                                    html! { <span>{ format!("โทร: {}", p.phone) }</span> }
                                                } else { html! {} }}
                                            </div>
                                        </div>
                                        <button type="button" class="btn btn-ghost btn-sm" onclick={on_back_overview.clone()}>
                                            { "← ดูวันนี้" }
                                        </button>
                                    </div>

                                    // Prominent Medical Safety Alerts
                                    { if allergy || (!p.underlying_disease.trim().is_empty() && p.underlying_disease.trim() != "ไม่มี") {
                                        html! {
                                            <div class="patient-safety-row">
                                                { if allergy {
                                                    html! {
                                                        <div class="safety-pill danger">
                                                            <strong>{ "⚠️ แพ้ยา:" }</strong>
                                                            <span>{ &p.drug_allergy }</span>
                                                        </div>
                                                    }
                                                } else { html! {} }}
                                                { if !p.underlying_disease.trim().is_empty() && p.underlying_disease.trim() != "ไม่มี" {
                                                    html! {
                                                        <div class="safety-pill warning">
                                                            <strong>{ "🩺 โรคประจำตัว:" }</strong>
                                                            <span>{ &p.underlying_disease }</span>
                                                        </div>
                                                    }
                                                } else { html! {} }}
                                            </div>
                                        }
                                    } else { html! {} }}

                                    // Large Inline Mode Tabs
                                    <div class="inline-tabs" role="tablist">
                                        <button
                                            type="button"
                                            role="tab"
                                            class={if treat_active { "inline-tab active" } else { "inline-tab" }}
                                            onclick={{
                                                let mode = mode.clone();
                                                move |_| mode.set(WorkspaceMode::PatientTreat)
                                            }}
                                        >{ "💉 ตรวจรักษา & สั่งยา" }</button>
                                        <button
                                            type="button"
                                            role="tab"
                                            class={if hist_active { "inline-tab active" } else { "inline-tab" }}
                                            onclick={{
                                                let mode = mode.clone();
                                                move |_| mode.set(WorkspaceMode::PatientHistory)
                                            }}
                                        >{ "📋 ประวัติ & พิมพ์เอกสาร" }</button>
                                        <button
                                            type="button"
                                            role="tab"
                                            class={if edit_active { "inline-tab active" } else { "inline-tab" }}
                                            onclick={{
                                                let mode = mode.clone();
                                                move |_| mode.set(WorkspaceMode::PatientEdit)
                                            }}
                                        >{ "✏️ แก้ไขข้อมูล" }</button>
                                    </div>

                                    // Embedded View Content
                                    <div class="embedded-pane">
                                        { match *mode {
                                            WorkspaceMode::PatientHistory => html! {
                                                <History
                                                    key={format!("hist-{}-{}", pid, *refresh_tick)}
                                                    id={pid.clone()}
                                                    embedded={true}
                                                    on_new_treatment={Some({
                                                        let mode = mode.clone();
                                                        Callback::from(move |_| mode.set(WorkspaceMode::PatientTreat))
                                                    })}
                                                    on_edit_patient={Some({
                                                        let mode = mode.clone();
                                                        Callback::from(move |_| mode.set(WorkspaceMode::PatientEdit))
                                                    })}
                                                    on_deleted={Some(on_patient_deleted)}
                                                />
                                            },
                                            WorkspaceMode::PatientEdit => html! {
                                                <EditPatient
                                                    key={format!("edit-{}", pid)}
                                                    patient_id={pid.clone()}
                                                    embedded={true}
                                                    on_saved={Some(on_patient_edited)}
                                                    on_cancel={Some({
                                                        let mode = mode.clone();
                                                        Callback::from(move |_| mode.set(WorkspaceMode::PatientHistory))
                                                    })}
                                                />
                                            },
                                            _ => html! {
                                                <Treatment
                                                    key={format!("treat-{}", pid)}
                                                    id={pid.clone()}
                                                    embedded={true}
                                                    on_saved={Some(on_treatment_saved)}
                                                    on_cancel={Some({
                                                        let selected_id = selected_id.clone();
                                                        let mode = mode.clone();
                                                        Callback::from(move |_| {
                                                            selected_id.set(None);
                                                            mode.set(WorkspaceMode::Overview);
                                                        })
                                                    })}
                                                />
                                            },
                                        }}
                                    </div>
                                </div>
                            }
                        },
                        _ => html! {
                            <div class="overview-pane">
                                // Stock & Expiry Alerts
                                { if !low_stock_drugs.is_empty() || !expiring_drugs.is_empty() {
                                    html! {
                                        <div class="alerts-row mb-4">
                                            { if !low_stock_drugs.is_empty() {
                                                html! {
                                                    <div class="alert-compact warning">
                                                        <span class="alert-icon">{ "📦" }</span>
                                                        <span>{ format!("ยาสต็อกต่ำ {} รายการ", low_stock_drugs.len()) }</span>
                                                        <Link<Route> to={Route::Drugs} classes="alert-link">{ "จัดการคลังยา →" }</Link<Route>>
                                                    </div>
                                                }
                                            } else { html! {} }}
                                            { if !expiring_drugs.is_empty() {
                                                html! {
                                                    <div class="alert-compact error">
                                                        <span class="alert-icon">{ "⏰" }</span>
                                                        <span>{ format!("ยาใกล้หมดอายุ {} รายการ", expiring_drugs.len()) }</span>
                                                        <Link<Route> to={Route::Drugs} classes="alert-link">{ "ตรวจสอบ →" }</Link<Route>>
                                                    </div>
                                                }
                                            } else { html! {} }}
                                        </div>
                                    }
                                } else { html! {} }}

                                // Helpful Guidance Banner
                                <div class="welcome-tip mb-4">
                                    <span class="welcome-tip-icon">{ "💡" }</span>
                                    <div>
                                        <strong>{ "วิธีใช้งานง่ายๆ ในหน้าเดียว:" }</strong>
                                        <span class="text-muted">
                                            { " เลือกชื่อคนไข้ทางซ้ายเพื่อตรวจรักษา/พิมพ์เอกสารได้ทันที หรือกด \"ลงทะเบียนคนไข้ใหม่\" ด้านบน" }
                                        </span>
                                    </div>
                                </div>

                                // Today's Appointments
                                <div class="overview-section mb-4">
                                    <div class="pane-header">
                                        <h2 class="pane-title">{ "🗓️ นัดหมายวันนี้" }</h2>
                                        <Link<Route> to={Route::Appointments} classes="btn btn-ghost btn-sm">
                                            { "ดูทั้งหมด →" }
                                        </Link<Route>>
                                    </div>
                                    { if today_appointments.is_empty() {
                                        html! {
                                            <div class="empty-state-minimal">
                                                <span class="empty-icon">{ "✨" }</span>
                                                <span>{ "ไม่มีนัดหมายค้างวันนี้" }</span>
                                            </div>
                                        }
                                    } else {
                                        html! {
                                            <div class="appointments-list">
                                                { for today_appointments.iter().take(6).map(|apt| {
                                                    let patient = patients.iter().find(|p| p.id == apt.patient_id);
                                                    let patient_name = patient
                                                        .map(|p| format!("{}{} {}", p.title, p.first_name, p.last_name))
                                                        .unwrap_or_else(|| apt.patient_name.clone());
                                                    let apt_pid = apt.patient_id.clone();
                                                    let on_pick = {
                                                        let selected_id = selected_id.clone();
                                                        let mode = mode.clone();
                                                        move |_| {
                                                            if !apt_pid.is_empty() {
                                                                selected_id.set(Some(apt_pid.clone()));
                                                                mode.set(WorkspaceMode::PatientTreat);
                                                            }
                                                        }
                                                    };
                                                    html! {
                                                        <button type="button" class="appointment-item clickable" onclick={on_pick}>
                                                            <div class="appointment-time">
                                                                <span class="time-icon">{ "🕐" }</span>
                                                                { &apt.time }
                                                            </div>
                                                            <div class="appointment-info">
                                                                <div class="appointment-name">{ patient_name }</div>
                                                                <div class="appointment-reason">{ &apt.reason }</div>
                                                            </div>
                                                            <span class="badge badge-warning">{ "ตรวจ ›" }</span>
                                                        </button>
                                                    }
                                                })}
                                            </div>
                                        }
                                    }}
                                </div>

                                // Today's Recent Treatments (easy reprint!)
                                <div class="overview-section">
                                    <div class="pane-header">
                                        <h2 class="pane-title">{ "🕒 คนไข้ที่ตรวจแล้ววันนี้" }</h2>
                                        <span class="pane-count">{ format!("{} รายการ", today_records.len()) }</span>
                                    </div>
                                    { if today_records.is_empty() {
                                        html! {
                                            <div class="empty-state-minimal">
                                                <span class="empty-icon">{ "🩺" }</span>
                                                <span>{ "ยังไม่มีรายการรักษาวันนี้" }</span>
                                            </div>
                                        }
                                    } else {
                                        html! {
                                            <div class="appointments-list">
                                                { for today_records.iter().take(6).map(|rec| {
                                                    let p = patients.iter().find(|pt| pt.id == rec.patient_id);
                                                    let name = p
                                                        .map(|pt| format!("{}{} {}", pt.title, pt.first_name, pt.last_name))
                                                        .unwrap_or_else(|| "ไม่ทราบชื่อ".to_string());
                                                    let time_str = rec.date.with_timezone(&Local).format("%H:%M น.").to_string();
                                                    let pid = rec.patient_id.clone();
                                                    let on_open_hist = {
                                                        let selected_id = selected_id.clone();
                                                        let mode = mode.clone();
                                                        move |_| {
                                                            selected_id.set(Some(pid.clone()));
                                                            mode.set(WorkspaceMode::PatientHistory);
                                                        }
                                                    };
                                                    html! {
                                                        <button type="button" class="appointment-item clickable" onclick={on_open_hist}>
                                                            <div class="appointment-time">{ time_str }</div>
                                                            <div class="appointment-info">
                                                                <div class="appointment-name">{ name }</div>
                                                                <div class="appointment-reason">
                                                                    { if rec.diagnosis.is_empty() { "ดูประวัติ/พิมพ์เอกสาร" } else { &rec.diagnosis } }
                                                                </div>
                                                            </div>
                                                            <span class="recent-price">{ format!("฿{:.0}", rec.price) }</span>
                                                        </button>
                                                    }
                                                })}
                                            </div>
                                        }
                                    }}
                                </div>
                            </div>
                        },
                    }}
                </section>
            </div>
        </div>
    }
}
