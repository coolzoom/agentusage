pub mod icons;
pub mod model;
pub mod providers;
pub mod secrets;
pub mod settings;
pub mod watchdog;
pub mod whips;

use model::ProviderUsage;
use settings::Settings;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Rect, State, WebviewWindow, WindowEvent};

const TRAY_ID: &str = "main-tray";

/// Blur events right after showing (app not yet active) must not hide the panel.
static LAST_SHOWN: Mutex<Option<Instant>> = Mutex::new(None);
/// Set when blur hides the panel, so the ball click that caused the blur doesn't re-open it.
static LAST_HIDDEN: Mutex<Option<Instant>> = Mutex::new(None);
static BALL_MOVE_GEN: AtomicU64 = AtomicU64::new(0);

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
    settings.ball_anchor = cur.ball_anchor;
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

#[derive(serde::Serialize, Clone)]
struct BallNudge {
    /// The agent has a watcher that can inject text.
    supported: bool,
    /// Watchdog enabled and this agent is watched.
    monitoring: bool,
    nudged: Vec<String>,
    failed: Vec<String>,
}

#[derive(serde::Serialize, Clone)]
struct WhipResult {
    agent: String,
    result: BallNudge,
}

/// Ball click (after the stage asked why): nudge the agent's stalled/stopped sessions in parallel.
/// Recorded on the leaderboard only when at least one session was actually nudged.
#[tauri::command]
async fn ball_nudge(app: AppHandle, agent: String, action: Option<String>, reason: Option<String>) -> BallNudge {
    let fallback = BallNudge { supported: true, monitoring: true, nudged: vec![], failed: vec!["内部错误".into()] };
    let (a, ag) = (app.clone(), agent.clone());
    let r = tauri::async_runtime::spawn_blocking(move || {
        use watchdog::types::SessionState;
        let supported = watchdog::WATCHABLE.iter().any(|(id, _)| *id == agent);
        let s = Settings::load();
        let monitoring = s.monitor.enabled && s.monitor.watched.iter().any(|w| w == &agent);
        if !supported || !monitoring {
            return BallNudge { supported, monitoring, nudged: vec![], failed: vec![] };
        }
        let wd = app.state::<watchdog::Watchdog>();
        let pick = |v: watchdog::WatchdogView| v.sessions.into_iter().filter(|x| x.agent == agent && matches!(x.state, SessionState::Stalled | SessionState::Stopped)).collect::<Vec<_>>();
        let mut targets = pick(wd.view());
        if targets.is_empty() {
            wd.tick(&app);
            targets = pick(wd.view());
        }
        let text = &s.monitor.nudge_text;
        let wd_ref: &watchdog::Watchdog = &wd;
        let results: Vec<(String, Result<String, String>)> = std::thread::scope(|sc| {
            let handles: Vec<_> = targets
                .iter()
                .map(|t| sc.spawn(move || (t.title.clone().unwrap_or_else(|| t.id.clone()), wd_ref.nudge_now(&t.agent, &t.id, text))))
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        let (mut nudged, mut failed) = (vec![], vec![]);
        for (label, r) in results {
            match r {
                Ok(_) => nudged.push(label),
                Err(e) => failed.push(format!("{label}：{e}")),
            }
        }
        let _ = app.emit("watchdog-updated", wd.view());
        BallNudge { supported, monitoring, nudged, failed }
    })
    .await
    .unwrap_or(fallback);
    if let (Some(action), Some(reason)) = (action, reason) {
        if !r.nudged.is_empty() && whips::ACTIONS.contains(&action.as_str()) && whips::REASONS.contains(&reason.as_str()) {
            let rec = whips::WhipRecord { at: chrono::Utc::now().timestamp_millis(), agent: ag.clone(), action, reason, sessions: r.nudged.len() as u32 };
            if whips::append(&rec).is_ok() {
                let _ = a.emit("whips-updated", ());
            }
        }
    }
    let _ = a.emit("whip-result", WhipResult { agent: ag, result: r.clone() });
    r
}

#[derive(serde::Serialize, Clone)]
struct WhipStart {
    agent: String,
    action: String,
}

fn resolve_action(a: &str) -> String {
    if whips::ACTIONS.contains(&a) {
        return a.to_string();
    }
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0) as usize;
    whips::ACTIONS[n % whips::ACTIONS.len()].to_string()
}

/// Covers the ball's monitor with the transparent stage window and starts the whip scene.
#[tauri::command]
fn start_whip(app: AppHandle, agent: String) {
    let Some(stage) = app.get_webview_window("stage") else { return };
    let monitor = app.get_webview_window("ball").and_then(|b| b.current_monitor().ok().flatten()).or_else(|| stage.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let s = m.scale_factor();
        let _ = stage.set_size(LogicalSize::new(m.size().width as f64 / s, m.size().height as f64 / s));
        let _ = stage.set_position(LogicalPosition::new(m.position().x as f64 / s, m.position().y as f64 / s));
    }
    let _ = stage.show();
    let _ = stage.set_focus();
    let action = resolve_action(&Settings::load().whip_action);
    let _ = app.emit_to("stage", "whip-start", WhipStart { agent, action });
}

#[tauri::command]
fn end_whip(app: AppHandle) {
    if let Some(stage) = app.get_webview_window("stage") {
        let _ = stage.hide();
    }
}

/// Leaderboard; `days` = today plus the previous N-1 days (0/1 = today only), None = all time.
#[tauri::command]
fn get_whip_stats(days: Option<u32>) -> whips::WhipStats {
    use chrono::{Duration as CDuration, Local, TimeZone};
    let since = days.and_then(|d| {
        let midnight = Local::now().date_naive().and_hms_opt(0, 0, 0)?;
        let today = Local.from_local_datetime(&midnight).earliest()?;
        Some((today - CDuration::days(d.saturating_sub(1) as i64)).timestamp_millis())
    });
    whips::stats(&whips::load(), since)
}

#[tauri::command]
fn clear_whip_log(app: AppHandle) -> Result<(), String> {
    whips::clear().map_err(|e| e.to_string())?;
    let _ = app.emit("whips-updated", ());
    Ok(())
}

/// PNG data URLs of installed agents' app icons (missing apps are omitted).
#[tauri::command]
async fn agent_icons(ids: Vec<String>) -> HashMap<String, String> {
    tauri::async_runtime::spawn_blocking(move || ids.into_iter().filter_map(|id| icons::data_url(&id).map(|u| (id, u))).collect()).await.unwrap_or_default()
}

/// Ball row anchor in logical points: (left edge, vertical center).
fn ball_anchor(win: &WebviewWindow) -> Option<(f64, f64)> {
    let scale = win.scale_factor().ok()?;
    let pos = win.outer_position().ok()?;
    let size = win.outer_size().ok()?;
    Some((pos.x as f64 / scale, (pos.y as f64 + size.height as f64 / 2.0) / scale))
}

/// Resizes the ball row (agents / ring counts changed), keeping its left edge and vertical center.
#[tauri::command]
fn set_ball_bounds(app: AppHandle, width: f64, height: f64) {
    let Some(win) = app.get_webview_window("ball") else { return };
    let Some((mut left, cy)) = ball_anchor(&win) else { return };
    let (width, height) = (width.clamp(40.0, 4000.0), height.clamp(40.0, 400.0));
    if let Ok(Some(m)) = win.current_monitor() {
        let s = m.scale_factor();
        let right = (m.position().x as f64 + m.size().width as f64) / s;
        left = left.min(right - width).max(m.position().x as f64 / s);
    }
    let _ = win.set_size(LogicalSize::new(width, height));
    let _ = win.set_position(LogicalPosition::new(left, cy - height / 2.0));
}

/// Opens/closes the detail panel under one ball (`left`/`width`: the ball's span inside the row, logical).
#[tauri::command]
fn toggle_panel(app: AppHandle, left: f64, width: f64) {
    let Some(ball) = app.get_webview_window("ball") else { return };
    let visible = app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false));
    let just_hidden = LAST_HIDDEN.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    if !visible && just_hidden {
        return;
    }
    let scale = ball.scale_factor().unwrap_or(2.0);
    let rect = match (ball.outer_position(), ball.outer_size()) {
        (Ok(p), Ok(s)) => Some(Rect {
            position: PhysicalPosition::new(p.x as f64 + left * scale, p.y as f64).into(),
            size: tauri::PhysicalSize::new(width * scale, s.height as f64).into(),
        }),
        _ => None,
    };
    toggle_window(&app, rect);
}

fn on_some_monitor(win: &WebviewWindow, (cx, cy): (f64, f64)) -> bool {
    win.available_monitors().unwrap_or_default().iter().any(|m| {
        let s = m.scale_factor();
        let (x, y) = (m.position().x as f64 / s, m.position().y as f64 / s);
        let (w, h) = (m.size().width as f64 / s, m.size().height as f64 / s);
        cx >= x && cx < x + w && cy >= y && cy < y + h
    })
}

fn place_ball(win: &WebviewWindow) {
    let saved = Settings::load().ball_anchor.filter(|&(x, y)| on_some_monitor(win, (x + 20.0, y)));
    let anchor = saved.or_else(|| {
        let m = win.primary_monitor().ok().flatten()?;
        let s = m.scale_factor();
        Some((m.position().x as f64 / s + m.size().width as f64 / s - 420.0, m.position().y as f64 / s + 140.0))
    });
    if let Some((left, cy)) = anchor {
        let scale = win.scale_factor().unwrap_or(2.0);
        let h = win.outer_size().map(|p| p.height as f64 / scale).unwrap_or(64.0);
        let _ = win.set_position(LogicalPosition::new(left, cy - h / 2.0));
    }
    let _ = win.show();
    let w = win.clone();
    win.on_window_event(move |e| {
        if let WindowEvent::Moved(_) = e {
            // Debounced: Moved fires continuously while dragging.
            let gen = BALL_MOVE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
            let w = w.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                if BALL_MOVE_GEN.load(Ordering::SeqCst) != gen {
                    return;
                }
                if let Some((x, y)) = ball_anchor(&w) {
                    let mut s = Settings::load();
                    s.ball_anchor = Some((x.round(), y.round()));
                    let _ = s.save();
                }
            });
        }
    });
}

fn toggle_ball(app: &AppHandle) {
    let Some(win) = app.get_webview_window("ball") else { return };
    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
    } else {
        let _ = win.show();
    }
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
        let outer = win.outer_size().ok();
        let w = outer.map(|s| s.width as f64).unwrap_or(380.0 * scale);
        let h = outer.map(|s| s.height as f64).unwrap_or(720.0 * scale);
        let mut x = pos.x + size.width / 2.0 - w / 2.0;
        let mut y = pos.y + size.height + 4.0 * scale;
        let monitor = win.monitor_from_point(pos.x, pos.y).ok().flatten().or_else(|| win.current_monitor().ok().flatten()).or_else(|| win.primary_monitor().ok().flatten());
        if let Some(m) = monitor {
            let (left, top) = (m.position().x as f64, m.position().y as f64);
            let right = left + m.size().width as f64;
            let bottom = top + m.size().height as f64;
            x = x.min(right - w - 8.0 * scale).max(left + 8.0 * scale);
            if y + h > bottom - 8.0 * scale {
                // No room below the anchor (ball near the bottom): open above it.
                y = (pos.y - h - 4.0 * scale).max(top + 30.0 * scale);
            }
        }
        let _ = win.set_position(PhysicalPosition::new(x, y));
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
        .invoke_handler(tauri::generate_handler![get_usage, refresh, get_settings, save_settings, set_token, set_pinned, quit, get_watchdog, set_watching, set_auto_nudge, nudge_now, dismiss_nudge, ball_nudge, agent_icons, set_ball_bounds, toggle_panel, start_whip, end_whip, get_whip_stats, clear_whip_log])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let refresh_i = MenuItem::with_id(app, "refresh", "立即刷新", true, None::<&str>)?;
            let ball_i = MenuItem::with_id(app, "ball", "显示/隐藏悬浮球", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "退出 AgentUsage", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&refresh_i, &ball_i, &quit_i])?;
            let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
            TrayIconBuilder::with_id(TRAY_ID)
                .icon(icon)
                .icon_as_template(true)
                .tooltip("AgentUsage")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "quit" => app.exit(0),
                    "ball" => toggle_ball(app),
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
                            *LAST_HIDDEN.lock().unwrap() = Some(Instant::now());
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

            match app.get_webview_window("ball") {
                Some(ball) => place_ball(&ball),
                None => toggle_window(app.handle(), None),
            }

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
