use yew::prelude::*;
use crate::models::Patient;
use crate::store::Store;
use yew_router::prelude::Link;
use crate::Route;
use web_sys::HtmlInputElement;

const PAGE_SIZE: usize = 50;

#[function_component(Search)]
pub fn search() -> Html {
    let patients = use_state(|| Store::get_patients());
    let search_term = use_state(|| String::new());
    let current_page = use_state(|| 0usize);
    
    let onsearch = {
        let search_term = search_term.clone();
        let current_page = current_page.clone();
        Callback::from(move |e: InputEvent| {
            let input: HtmlInputElement = e.target_unchecked_into();
            search_term.set(input.value());
            current_page.set(0);
        })
    };
    
    let filtered_patients: Vec<Patient> = patients.iter().filter(|p| {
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

        p.hn.to_lowercase().contains(&term) ||
        p.first_name.to_lowercase().contains(&term) ||
        p.last_name.to_lowercase().contains(&term) ||
        full_name.contains(&term) ||
        titled_full_name.contains(&term) ||
        p.citizen_id.contains(&term) ||
        p.phone.contains(&term) ||
        (!digits_term.is_empty() && (phone_digits.contains(&digits_term) || cid_digits.contains(&digits_term)))
    }).cloned().collect();

    let total_filtered = filtered_patients.len();
    let total_pages = if total_filtered == 0 { 1 } else { (total_filtered + PAGE_SIZE - 1) / PAGE_SIZE };
    let page = (*current_page).min(total_pages.saturating_sub(1));
    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(total_filtered);
    let page_items = &filtered_patients[start..end];

    let on_prev = {
        let current_page = current_page.clone();
        Callback::from(move |_| {
            if *current_page > 0 {
                current_page.set(*current_page - 1);
            }
        })
    };

    let on_next = {
        let current_page = current_page.clone();
        Callback::from(move |_| {
            if *current_page + 1 < total_pages {
                current_page.set(*current_page + 1);
            }
        })
    };

    html! {
        <>
            <div class="page-header flex justify-between items-center">
                <div>
                    <h1 class="page-title">{ "รายชื่อผู้ป่วย" }</h1>
                    <p class="page-subtitle">
                        { if search_term.trim().is_empty() {
                            format!("ทั้งหมด {} คน", patients.len())
                        } else {
                            format!("พบ {} คน (จากทั้งหมด {} คน)", total_filtered, patients.len())
                        }}
                    </p>
                </div>
                <Link<Route> to={Route::Register} classes="btn btn-primary">
                    { "+ ลงทะเบียนใหม่" }
                </Link<Route>>
            </div>
            
            <div class="card">
                <div class="search-input-wrap mb-6">
                    <span class="search-input-icon">{ "🔍" }</span>
                    <input type="search" 
                        value={(*search_term).clone()}
                        placeholder="ค้นหาด้วยชื่อ, HN, เบอร์โทร, หรือเลขบัตรประชาชน..." 
                        oninput={onsearch} />
                </div>
                
                { if filtered_patients.is_empty() {
                    html! {
                        <div class="empty-state-interactive">
                            <div class="empty-state-illustration">
                                <span class="emoji">{ "👥" }</span>
                            </div>
                            <h3 class="empty-state-title">{ "ไม่พบผู้ป่วย" }</h3>
                            <p class="empty-state-description">
                                { "ลองค้นหาด้วยชื่อ, HN, เบอร์โทร, หรือเลขบัตรประชาชน" }<br/>
                                { "หรือลงทะเบียนผู้ป่วยใหม่เข้าสู่ระบบ" }
                            </p>
                            <div class="empty-state-action">
                                <Link<Route> to={Route::Register} classes="btn btn-primary btn-lg">
                                    { "➕ ลงทะเบียนผู้ป่วยใหม่" }
                                </Link<Route>>
                            </div>
                        </div>
                    }
                } else {
                    html! {
                        <>
                            <table class="data-table">
                                <thead>
                                    <tr>
                                        <th>{ "HN" }</th>
                                        <th>{ "ชื่อ-นามสกุล" }</th>
                                        <th>{ "เลขบัตรประชาชน" }</th>
                                        <th>{ "แพ้ยา" }</th>
                                        <th>{ "จัดการ" }</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    { for page_items.iter().map(|p| {
                                        let allergy = if p.drug_allergy.is_empty() || p.drug_allergy.to_lowercase() == "none" || p.drug_allergy == "ไม่มี" {
                                            html! { <span class="text-muted">{ "ไม่มี" }</span> }
                                        } else {
                                            html! { <span class="badge badge-error">{ &p.drug_allergy }</span> }
                                        };
                                        
                                        html! {
                                            <tr key={p.id.clone()}>
                                                <td>
                                                    <span class="font-mono font-semibold">{ &p.hn }</span>
                                                </td>
                                                <td>
                                                    <div class="font-semibold">{ format!("{}{} {}", p.title, p.first_name, p.last_name) }</div>
                                                </td>
                                                <td class="font-mono">{ &p.citizen_id }</td>
                                                <td>{ allergy }</td>
                                                <td>
                                                    <div class="flex gap-2">
                                                        <Link<Route> to={Route::Treatment { id: p.id.clone() }} classes="btn btn-primary btn-sm">
                                                            { "💊 รักษา" }
                                                        </Link<Route>>
                                                        <Link<Route> to={Route::History { id: p.id.clone() }} classes="btn btn-secondary btn-sm">
                                                            { "📋 ประวัติ" }
                                                        </Link<Route>>
                                                    </div>
                                                </td>
                                            </tr>
                                        }
                                    })}
                                </tbody>
                            </table>

                            { if total_pages > 1 {
                                html! {
                                    <div class="flex justify-between items-center mt-6">
                                        <button type="button" class="btn btn-secondary btn-sm" disabled={page == 0} onclick={on_prev}>
                                            { "← ก่อนหน้า" }
                                        </button>
                                        <span class="text-muted">
                                            { format!("หน้า {} / {} (แสดง {}-{} จาก {} คน)", page + 1, total_pages, start + 1, end, total_filtered) }
                                        </span>
                                        <button type="button" class="btn btn-secondary btn-sm" disabled={page + 1 >= total_pages} onclick={on_next}>
                                            { "ถัดไป →" }
                                        </button>
                                    </div>
                                }
                            } else { html! {} }}
                        </>
                    }
                }}
            </div>
        </>
    }
}
