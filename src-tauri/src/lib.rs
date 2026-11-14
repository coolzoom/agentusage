pub mod model;
pub mod providers;
pub mod secrets;
pub mod settings;
pub mod watchdog;

use model::ProviderUsage;
use settings::Settings;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Rect, State, WindowEvent};

const TRAY_ID: &str = "main-tray";

/// Blur events right after showing (app not yet active) must not hide the panel.
static LAST_SHOWN: Mutex<Option<Instant>> = Mutex::new(None);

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
    let settings = Settings::load();
    let providers = settings
        .ordered_ids()
        .into_iter()
        .filter_map(|id| providers::PROVIDERS.iter().find(|p| p.0 == id))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    SettingsView { settings, tokens: settings::token_flags(), providers }
}

#[tauri::command]
fn save_settings(app: AppHandle, mut settings: Settings) -> Result<(), String> {
    let cur = Settings::load();
    settings.panel_height = cur.panel_height;
    settings.panel_width = cur.panel_width;
    settings.pin_panel = cur.pin_panel;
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
fn set_pinned(pinned: bool) -> Result<(), String> {
    let mut s = Settings::load();
    s.pin_panel = pinned;
    s.save().map_err(|e| e.to_string())
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn get_watchdog(state: State<'_, watchdog::Watchdog>) -> watchdog::WatchdogView {
    state.view()
}

#[tauri::command]
fn set_watching(id: String, enabled: bool) -> Result<(), String> {
    let mut s = Settings::load();
    if enabled && !s.monitor.watched.iter().any(|w| w == &id) {
        s.monitor.watched.push(id);
    } else if !enabled {
        s.monitor.watched.retain(|w| w != &id);
        s.monitor.auto_nudge.retain(|w| w != &id);
    }
    s.save().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_auto_nudge(id: String, enabled: bool) -> Result<(), String> {
    let mut s = Settings::load();
    if enabled && !s.monitor.auto_nudge.iter().any(|w| w == &id) {
        s.monitor.auto_nudge.push(id);
    } else if !enabled {
        s.monitor.auto_nudge.retain(|w| w != &id);
    }
    s.save().map_err(|e| e.to_string())
}

#[tauri::command]
fn nudge_now(state: State<'_, watchdog::Watchdog>, agent: String, session: String, text: Option<String>) -> Result<String, String> {
    let text = text.unwrap_or_else(|| Settings::load().monitor.nudge_text.clone());
    state.nudge_now(&agent, &session, &text)
}

#[tauri::command]
fn dismiss_nudge(state: State<'_, watchdog::Watchdog>, agent: String, session: String) {
    state.dismiss(&agent, &session);
}

const PANEL_WIDTH: f64 = 380.0;
const PANEL_MIN_WIDTH: f64 = 360.0;
const PANEL_MIN_HEIGHT: f64 = 260.0;

/// Restores the saved size, or defaults on first run.
fn apply_saved_size(win: &tauri::WebviewWindow) {
    let Ok(Some(m)) = win.primary_monitor() else { return };
    let s = Settings::load();
    let screen_h = m.size().height as f64 / m.scale_factor();
    let screen_w = m.size().width as f64 / m.scale_factor();
    let max_h = (screen_h - 60.0).max(PANEL_MIN_HEIGHT);
    let max_w = (screen_w - 60.0).max(PANEL_MIN_WIDTH);
    let h = s.panel_height.unwrap_or(720.0).clamp(PANEL_MIN_HEIGHT, max_h);
    let w = s.panel_width.unwrap_or(PANEL_WIDTH).clamp(PANEL_MIN_WIDTH, max_w);
    let _ = win.set_size(LogicalSize::new(w, h));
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
    } else if let Ok(Some(m)) = win.primary_monitor() {
        // No tray rect (launch / reopen, or icon hidden behind the notch): pin under the menu bar's right edge.
        let scale = m.scale_factor();
        let w = win.outer_size().map(|s| s.width as f64).unwrap_or(380.0 * scale);
        let x = m.position().x as f64 + m.size().width as f64 - w - 12.0 * scale;
        let _ = win.set_position(PhysicalPosition::new(x, m.position().y as f64 + 40.0 * scale));
    }
    *LAST_SHOWN.lock().unwrap() = Some(Instant::now());
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit("popover-shown", ());
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .manage(watchdog::Watchdog::default())
        .invoke_handler(tauri::generate_handler![get_usage, refresh, get_settings, save_settings, set_token, set_pinned, quit, get_watchdog, set_watching, set_auto_nudge, nudge_now, dismiss_nudge])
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
                apply_saved_size(&win);
                let w = win.clone();
                win.on_window_event(move |e| match e {
                    WindowEvent::Focused(false) => {
                        let recent = LAST_SHOWN.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
                        if !recent && !Settings::load().pin_panel {
                            let _ = w.hide();
                        }
                    }
                    WindowEvent::Resized(size) if w.is_visible().unwrap_or(false) => {
                        let scale = w.scale_factor().unwrap_or(2.0);
                        let (h, wd) = (size.height as f64 / scale, size.width as f64 / scale);
                        let mut s = Settings::load();
                        let mut dirty = false;
                        if h >= PANEL_MIN_HEIGHT && s.panel_height.is_none_or(|old| (old - h).abs() >= 1.0) {
                            s.panel_height = Some(h.round());
                            dirty = true;
                        }
                        if wd >= PANEL_MIN_WIDTH && s.panel_width.is_none_or(|old| (old - wd).abs() >= 1.0) {
                            s.panel_width = Some(wd.round());
                            dirty = true;
                        }
                        if dirty {
                            let _ = s.save();
                        }
                    }
                    _ => {}
                });
            }

            toggle_window(app.handle(), None);

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    do_refresh(&handle).await;
                    let mins = Settings::load().refresh_minutes.max(1);
                    tokio::time::sleep(Duration::from_secs(mins * 60)).await;
                }
            });

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    let h = handle.clone();
                    let _ = tauri::async_runtime::spawn_blocking(move || h.state::<watchdog::Watchdog>().tick(&h)).await;
                    let secs = Settings::load().monitor.interval_secs.max(10);
                    tokio::time::sleep(Duration::from_secs(secs)).await;
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, _e| {
            // Re-opening the app (Finder / `open` / Spotlight) shows the panel even if the tray icon is hidden.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _e {
                toggle_window(_app, None);
            }
        });
}
