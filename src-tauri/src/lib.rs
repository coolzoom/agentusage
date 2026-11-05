pub mod model;
pub mod providers;
pub mod secrets;
pub mod settings;

use model::ProviderUsage;
use settings::Settings;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Rect, State, WindowEvent};

const TRAY_ID: &str = "main-tray";

#[derive(Default)]
struct AppState {
    usage: Mutex<Vec<ProviderUsage>>,
    last: Mutex<Option<Instant>>,
    refreshing: AtomicBool,
}

async fn do_refresh(app: &AppHandle) -> Vec<ProviderUsage> {
    let state = app.state::<AppState>();
    if state.refreshing.swap(true, Ordering::SeqCst) {
        return state.usage.lock().unwrap().clone();
    }
    let _ = app.emit("usage-refreshing", true);
    let s = Settings::load();
    let usage = providers::fetch_all(&s).await;
    *state.usage.lock().unwrap() = usage.clone();
    *state.last.lock().unwrap() = Some(Instant::now());
    state.refreshing.store(false, Ordering::SeqCst);
    update_tray_title(app, &usage, &s);
    let _ = app.emit("usage-updated", &usage);
    usage
}

fn update_tray_title(app: &AppHandle, usage: &[ProviderUsage], s: &Settings) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return };
    let max = usage.iter().filter_map(|u| u.max_used_percent()).fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))));
    let title = match (s.show_tray_percent, max) {
        (true, Some(m)) => Some(format!("{:.0}%", m)),
        _ => None,
    };
    let _ = tray.set_title(title);
}

#[tauri::command]
fn get_usage(state: State<'_, AppState>) -> Vec<ProviderUsage> {
    state.usage.lock().unwrap().clone()
}

#[tauri::command]
async fn refresh(app: AppHandle, force: bool) -> Vec<ProviderUsage> {
    if force {
        secrets::keychain::clear_cache();
    } else {
        let state = app.state::<AppState>();
        let fresh = state.last.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(60));
        if fresh {
            return state.usage.lock().unwrap().clone();
        }
    }
    do_refresh(&app).await
}

#[derive(serde::Serialize)]
struct SettingsView {
    settings: Settings,
    tokens: HashMap<String, bool>,
    providers: Vec<(String, String)>,
}

#[tauri::command]
fn get_settings() -> SettingsView {
    SettingsView {
        settings: Settings::load(),
        tokens: settings::token_flags(),
        providers: providers::PROVIDERS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    settings.save().map_err(|e| e.to_string())?;
    let usage = app.state::<AppState>().usage.lock().unwrap().clone();
    update_tray_title(&app, &usage, &settings);
    Ok(())
}

#[tauri::command]
fn set_token(id: String, token: String) -> Result<(), String> {
    secrets::keychain::set_own(&format!("{id}.token"), &token).map_err(|e| e.to_string())
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

fn toggle_window(app: &AppHandle, rect: Option<Rect>) {
    let Some(win) = app.get_webview_window("main") else { return };
    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
        return;
    }
    if let Some(rect) = rect {
        let scale = win.scale_factor().unwrap_or(2.0);
        let pos = rect.position.to_physical::<f64>(scale);
        let size = rect.size.to_physical::<f64>(scale);
        let w = win.outer_size().map(|s| s.width as f64).unwrap_or(380.0 * scale);
        let mut x = pos.x + size.width / 2.0 - w / 2.0;
        if let Ok(Some(m)) = win.current_monitor().or_else(|_| win.primary_monitor()) {
            let right = m.position().x as f64 + m.size().width as f64;
            x = x.min(right - w - 8.0 * scale).max(m.position().x as f64 + 8.0 * scale);
        }
        let _ = win.set_position(PhysicalPosition::new(x, pos.y + size.height + 4.0 * scale));
    }
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit("popover-shown", ());
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![get_usage, refresh, get_settings, save_settings, set_token, quit])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let refresh_i = MenuItem::with_id(app, "refresh", "立即刷新", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "退出 AgentUsage", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&refresh_i, &quit_i])?;
            let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
            TrayIconBuilder::with_id(TRAY_ID)
                .icon(icon)
                .icon_as_template(true)
                .tooltip("AgentUsage")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "quit" => app.exit(0),
                    "refresh" => {
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move { do_refresh(&app).await });
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } = e {
                        toggle_window(tray.app_handle(), Some(rect));
                    }
                })
                .build(app)?;

            if let Some(win) = app.get_webview_window("main") {
                let w = win.clone();
                win.on_window_event(move |e| {
                    if let WindowEvent::Focused(false) = e {
                        let _ = w.hide();
                    }
                });
            }

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    do_refresh(&handle).await;
                    let mins = Settings::load().refresh_minutes.max(1);
                    tokio::time::sleep(Duration::from_secs(mins * 60)).await;
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
