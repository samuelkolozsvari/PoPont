#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod import;
mod live;
mod model;
mod qini;
mod server;
mod store;
mod text;
mod windows;

use app::{App, Cmd, Effect};
use serde_json::{Value, json};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

struct Shared {
    app: Mutex<App>,
    /// Things the operator should know: a missing monitor, a busy port.
    problems: Mutex<Vec<String>>,
    api: Mutex<String>,
}

/// One failed command must not block every later one, so a lock left behind by it is simply taken.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Runs one command and tells the windows. The lock is released before any window is touched.
fn run(handle: &AppHandle, cmd: Cmd) -> Result<Value, String> {
    let (value, effect) = lock(&handle.state::<Shared>().app).run(cmd)?;
    publish(handle, &effect);
    Ok(value)
}

fn publish(handle: &AppHandle, effect: &Effect) {
    if effect.windows {
        sync_windows(handle);
    }
    if effect.live {
        let snapshot = lock(&handle.state::<Shared>().app).snapshot();
        let _ = handle.emit("live", snapshot);
    }
    if effect.lists {
        let _ = handle.emit("lists", ());
    }
}

fn sync_windows(handle: &AppHandle) {
    let shared = handle.state::<Shared>();
    let outputs = lock(&shared.app).open_outputs();
    *lock(&shared.problems) = windows::sync(handle, &outputs);
    let _ = handle.emit("status", status(handle));
}

fn status(handle: &AppHandle) -> Value {
    let shared = handle.state::<Shared>();
    json!({ "problems": *lock(&shared.problems), "api": *lock(&shared.api), "screens": lock(&shared.app).screens, "pixels": lock(&shared.app).pixels })
}

// Async commands run outside the main thread, which is needed to open windows on Windows.
#[tauri::command]
async fn call(app: AppHandle, cmd: Cmd) -> Result<Value, String> {
    run(&app, cmd)
}

#[tauri::command]
async fn get_status(app: AppHandle) -> Value {
    status(&app)
}

#[tauri::command]
async fn fonts() -> &'static [String] {
    static FONTS: OnceLock<Vec<String>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let names = db.faces().filter_map(|f| f.families.first()).map(|f| f.0.clone()).filter(|n| !n.starts_with('.'));
        names.collect::<std::collections::BTreeSet<_>>().into_iter().collect()
    })
}

#[tauri::command]
async fn toggle_full(window: WebviewWindow) {
    windows::toggle_full(&window);
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

fn menu(h: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id: &str, text: &str, key: Option<&str>| MenuItem::with_id(h, id, text, true, key);
    let line = || PredefinedMenuItem::separator(h);
    let app = Submenu::with_items(h, "PoPont", true, &[
        &PredefinedMenuItem::about(h, Some("About PoPont"), None)?,
        &line()?,
        &item("settings", "Settings…", Some("CmdOrCtrl+,"))?,
        &line()?,
        &PredefinedMenuItem::hide(h, None)?,
        &item("quit", "Quit PoPont", Some("CmdOrCtrl+Q"))?,
    ])?;
    let file = Submenu::with_items(h, "File", true, &[
        &item("new_song", "New Song…", Some("CmdOrCtrl+N"))?,
        &line()?,
        &item("load_schedule", "Open Schedule…", Some("CmdOrCtrl+O"))?,
        &item("save_schedule", "Save Schedule…", Some("CmdOrCtrl+Shift+S"))?,
        &line()?,
        &item("load_layout", "Open Output Layout…", None)?,
        &item("save_layout", "Save Output Layout…", None)?,
        &line()?,
        &item("data", "Import and Backup…", Some("CmdOrCtrl+I"))?,
    ])?;
    let edit = Submenu::with_items(h, "Edit", true, &[
        &PredefinedMenuItem::undo(h, None)?,
        &PredefinedMenuItem::redo(h, None)?,
        &line()?,
        &PredefinedMenuItem::cut(h, None)?,
        &PredefinedMenuItem::copy(h, None)?,
        &PredefinedMenuItem::paste(h, None)?,
        &PredefinedMenuItem::select_all(h, None)?,
        &line()?,
        &item("bible", "Bible Settings…", None)?,
    ])?;
    let view = Submenu::with_items(h, "View", true, &[
        &item("lyrics", "Lyrics", Some("CmdOrCtrl+1"))?,
        &item("scripture", "Scripture", Some("CmdOrCtrl+2"))?,
        &item("outputs", "Outputs", Some("CmdOrCtrl+3"))?,
        &line()?,
        &item("theme", "Switch Light/Dark Appearance", None)?,
        &item("keys", "Keyboard Shortcuts", None)?,
    ])?;
    let window = Submenu::with_items(h, "Window", true, &[&PredefinedMenuItem::minimize(h, None)?, &PredefinedMenuItem::maximize(h, None)?])?;
    Menu::with_items(h, &[&app, &file, &edit, &view, &window])
}

/// Every two seconds: react to plugged and unplugged monitors, and keep trying a busy port.
fn watch(handle: AppHandle) {
    let mut first = true;
    let mut listening: Option<(u16, bool)> = None;
    loop {
        let shared = handle.state::<Shared>();
        let (screens, pixels): (Vec<_>, Vec<_>) = windows::screens(&handle).into_iter().map(|s| { let px = s.pixels(); (s.target, px) }).unzip();
        let (changed, settings) = {
            let mut app = lock(&shared.app);
            let changed = app.set_screens(screens, pixels).unwrap_or_else(|e| { eprintln!("Could not save the outputs: {e}"); true });
            (changed, app.settings.clone())
        };
        if changed || first {
            sync_windows(&handle);
            // Windows draws the menu bar from the window theme, so follow the app's light/dark setting.
            #[cfg(target_os = "windows")]
            if let Some(w) = handle.get_webview_window("main") {
                let _ = w.set_theme(Some(if settings.light { tauri::Theme::Light } else { tauri::Theme::Dark }));
            }
            let snapshot = lock(&shared.app).snapshot();
            let _ = handle.emit("live", snapshot);
            first = false;
        }
        let want = (settings.api_port, settings.api_lan);
        if listening.is_none() {
            let text = match server::bind(want.0, want.1) {
                Ok(listener) => {
                    let h = handle.clone();
                    std::thread::spawn(move || server::serve(listener, move |r| answer(&h, &r)));
                    listening = Some(want);
                    format!("Web control: port {}", want.0)
                }
                Err(e) => format!("Web control off: {e}"),
            };
            set_api(&handle, text);
        } else if listening != Some(want) {
            set_api(&handle, "Web control: restart PoPont to use the new setting".into());
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn set_api(handle: &AppHandle, text: String) {
    let shared = handle.state::<Shared>();
    let old = std::mem::replace(&mut *lock(&shared.api), text.clone());
    if old != text {
        let _ = handle.emit("status", status(handle));
    }
}

fn answer(handle: &AppHandle, r: &server::Request) -> server::Reply {
    let text = |status, body: String| server::Reply { status, kind: "text/plain; charset=utf-8", body: body.into_bytes() };
    #[cfg(debug_assertions)]
    if let Some(reply) = test_bridge(handle, r) {
        return reply;
    }
    if r.method != "GET" {
        return text("405 Method Not Allowed", "Use GET".into());
    }
    let result = lock(&handle.state::<Shared>().app).http(&r.path);
    match result {
        Some((body, effect)) => {
            publish(handle, &effect);
            text("200 OK", body)
        }
        None => text("404 Not Found", "Unknown address".into()),
    }
}

/// Lets a normal browser show the operator page during development. Never part of a release build,
/// and off unless POPONT_DEV is set.
#[cfg(debug_assertions)]
fn test_bridge(handle: &AppHandle, r: &server::Request) -> Option<server::Reply> {
    std::env::var_os("POPONT_DEV")?;
    let js = |v: Value| server::Reply { status: "200 OK", kind: "application/json", body: v.to_string().into_bytes() };
    match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/dev/call") => Some(js(match serde_json::from_str(&r.body).map_err(|e| e.to_string()).and_then(|c| run(handle, c)) {
            Ok(v) => json!({ "ok": v }),
            Err(e) => json!({ "err": e }),
        })),
        ("POST", "/dev/quit") => {
            quit(handle.clone());
            Some(js(Value::Null))
        }
        ("GET", "/dev/status") => Some(js(status(handle))),
        ("GET", "/dev/fonts") => Some(js(json!(tauri::async_runtime::block_on(fonts())))),
        ("GET", p) => {
            let name = p.strip_prefix("/ui/").filter(|n| !n.contains(".."))?;
            let body = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join(name)).ok()?;
            let kind = match name.rsplit('.').next() { Some("js") => "text/javascript", Some("css") => "text/css", _ => "text/html; charset=utf-8" };
            Some(server::Reply { status: "200 OK", kind, body })
        }
        _ => None,
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(windows::Windows::default())
        .menu(menu)
        .on_menu_event(|app, e| drop(app.emit("menu", e.id().0.as_str())))
        .on_window_event(|w, e| {
            if w.label() == "error" {
                return; // closing it ends the app
            }
            if let WindowEvent::CloseRequested { api, .. } = e {
                // Outputs close only from the settings; the main window asks first.
                api.prevent_close();
                if w.label() == "main" {
                    windows::ask_to_quit(w.app_handle());
                }
            }
        })
        .setup(|app| {
            let dir = match std::env::var_os("POPONT_DATA") {
                Some(d) => d.into(),
                None => app.path().app_data_dir()?,
            };
            let state = match App::open(&dir) {
                Ok(state) => state,
                Err(e) => {
                    let text = format!("PoPont could not open its data in {}.\n\n{e}\n\nBackups of your library are in the “backups” folder there.", dir.display());
                    // A page, because the system's message box closes by itself this early in the start.
                    WebviewWindowBuilder::new(app, "error", WebviewUrl::App("error.html".into()))
                        .initialization_script(format!("window.ERROR = {};", json!(text)))
                        .title("PoPont cannot start")
                        .inner_size(560.0, 300.0)
                        .build()?;
                    return Ok(());
                }
            };
            app.manage(Shared { app: Mutex::new(state), problems: Mutex::default(), api: Mutex::new("Web control: starting".into()) });
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("PoPont")
                .inner_size(1440.0, 860.0)
                .min_inner_size(1100.0, 680.0)
                .disable_drag_drop_handler() // the page handles its own drag and drop
                .build()?;
            let handle = app.handle().clone();
            #[cfg(target_os = "macos")]
            windows::guard_system_quit(&handle);
            std::thread::spawn(move || watch(handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call, get_status, fonts, toggle_full, quit])
        .run(tauri::generate_context!())
        .expect("PoPont could not start");
}
