use yew::prelude::*;
use yew_router::prelude::*;
use crate::Route;
use crate::store::Store;

#[function_component(Sidebar)]
pub fn sidebar() -> Html {
    let route = use_route::<Route>();
    let settings = Store::get_settings();
    let font_size = use_state(|| settings.font_size.clone());
    let low_stock_count = Store::get_low_stock_drugs().len();
    let appointment_count = Store::get_today_appointments().len();

    let is_workspace = matches!(
        route,
        Some(Route::Home)
            | Some(Route::Search)
            | Some(Route::Register)
            | Some(Route::Treatment { .. })
            | Some(Route::History { .. })
            | Some(Route::EditPatient { .. })
            | Some(Route::Appointments)
            | None
    );
    let is_drugs = matches!(route, Some(Route::Drugs));
    let is_finance = matches!(route, Some(Route::Report) | Some(Route::Expenses));
    let is_settings = matches!(route, Some(Route::Settings));

    let set_size = {
        let font_size = font_size.clone();
        Callback::from(move |size: &'static str| {
            font_size.set(size.to_string());
            crate::set_font_size(size);
            let mut s = Store::get_settings();
            s.font_size = size.to_string();
            Store::save_settings(s);
        })
    };

    let tab_class = |active: bool| -> Classes {
        if active {
            classes!("topbar-tab", "active")
        } else {
            classes!("topbar-tab")
        }
    };

    let size_btn_class = |target: &str| -> Classes {
        if *font_size == target {
            classes!("font-toggle-btn", "active")
        } else {
            classes!("font-toggle-btn")
        }
    };

    html! {
        <header class="topbar no-print">
            <div class="topbar-inner">
                <Link<Route> to={Route::Home} classes="topbar-brand">
                    <div class="topbar-logo">{ "🏥" }</div>
                    <div class="topbar-brand-text">
                        <span class="topbar-title">{ "ClinicCare" }</span>
                        <span class="topbar-version">{ format!("v{}", env!("CARGO_PKG_VERSION")) }</span>
                    </div>
                </Link<Route>>

                <nav class="topbar-nav" aria-label="เมนูหลัก">
                    <Link<Route> to={Route::Home} classes={tab_class(is_workspace)}>
                        <span class="topbar-tab-icon">{ "🩺" }</span>
                        <span>{ "หน้าหลัก" }</span>
                        { if appointment_count > 0 {
                            html! { <span class="topbar-badge">{ appointment_count }</span> }
                        } else { html! {} }}
                    </Link<Route>>

                    <Link<Route> to={Route::Drugs} classes={tab_class(is_drugs)}>
                        <span class="topbar-tab-icon">{ "💊" }</span>
                        <span>{ "คลังยา" }</span>
                        { if low_stock_count > 0 {
                            html! { <span class="topbar-badge warning">{ low_stock_count }</span> }
                        } else { html! {} }}
                    </Link<Route>>

                    <Link<Route> to={Route::Report} classes={tab_class(is_finance)}>
                        <span class="topbar-tab-icon">{ "📊" }</span>
                        <span>{ "รายรับ-รายจ่าย" }</span>
                    </Link<Route>>

                    <Link<Route> to={Route::Settings} classes={tab_class(is_settings)}>
                        <span class="topbar-tab-icon">{ "⚙️" }</span>
                        <span>{ "ตั้งค่า" }</span>
                    </Link<Route>>
                </nav>

                <div class="topbar-tools">
                    <div class="font-toggle" role="group" aria-label="ปรับขนาดตัวอักษร">
                        <button
                            type="button"
                            class={size_btn_class("medium")}
                            title="ตัวอักษรปกติ"
                            onclick={{
                                let set_size = set_size.clone();
                                move |_| set_size.emit("medium")
                            }}
                        >{ "ก-" }</button>
                        <button
                            type="button"
                            class={size_btn_class("large")}
                            title="ตัวอักษรใหญ่ (แนะนำ)"
                            onclick={{
                                let set_size = set_size.clone();
                                move |_| set_size.emit("large")
                            }}
                        >{ "ก" }</button>
                        <button
                            type="button"
                            class={size_btn_class("xlarge")}
                            title="ตัวอักษรใหญ่มาก"
                            onclick={{
                                let set_size = set_size.clone();
                                move |_| set_size.emit("xlarge")
                            }}
                        >{ "ก+" }</button>
                    </div>
                </div>
            </div>
        </header>
    }
}
