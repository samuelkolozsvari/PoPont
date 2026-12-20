//! The windows the congregation sees, and which monitor each belongs to.
use crate::model::{Output, Target};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Monitor, WebviewUrl, WebviewWindow, WebviewWindowBuilder, utils::config::BackgroundThrottlingPolicy};

#[derive(Default)]
pub struct Windows(Mutex<State>);

#[derive(Default)]
struct State {
    open: HashMap<u32, (Target, WebviewWindow)>,
    /// Window names must be new each time: a closing window keeps its name for a moment.
    count: u32,
}

pub struct Screen {
    monitor: Monitor,
    pub target: Target,
}

/// Position and size in points, which stay the same for a monitor whatever its sharpness setting.
fn describe(m: &Monitor, names: &[(i32, i32, String)]) -> Target {
    let s = m.scale_factor();
    let pt = |v: i32| (v as f64 / s).round() as i32;
    let (p, z) = (m.position(), m.size());
    let (x, y) = (pt(p.x), pt(p.y));
    let name = names.iter().find(|n| (n.0, n.1) == (x, y)).map(|n| n.2.clone()).or(m.name().cloned()).unwrap_or_default();
    Target::Monitor { name, x, y, w: pt(z.width as i32), h: pt(z.height as i32) }
}

/// The names people know ("EPSON PJ") by position. Elsewhere the system name is already fine.
#[cfg(target_os = "macos")]
fn names(app: &AppHandle) -> Vec<(i32, i32, String)> {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = app.run_on_main_thread(move || {
        let Some(main) = objc2_foundation::MainThreadMarker::new() else { return };
        let screens = objc2_app_kit::NSScreen::screens(main);
        let top = screens.iter().next().map_or(0.0, |s| s.frame().size.height); // AppKit counts from the bottom
        let list = screens.iter().map(|s| {
            let f = s.frame();
            (f.origin.x as i32, (top - f.origin.y - f.size.height) as i32, s.localizedName().to_string())
        });
        let _ = tx.send(list.collect());
    });
    rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or_default()
}
#[cfg(not(target_os = "macos"))]
fn names(_: &AppHandle) -> Vec<(i32, i32, String)> {
    vec![]
}

impl Screen {
    pub fn pixels(&self) -> (i32, i32) {
        let z = self.monitor.size();
        (z.width as i32, z.height as i32)
    }
}

pub fn screens(app: &AppHandle) -> Vec<Screen> {
    let all = app.get_webview_window("main").and_then(|w| w.available_monitors().ok()).unwrap_or_default();
    let names = names(app);
    all.into_iter().map(|monitor| Screen { target: describe(&monitor, &names), monitor }).collect()
}

/// The same monitor again, even when the others were rearranged or its resolution changed. A monitor
/// in `claimed` belongs to another output, so only an output set to exactly that one may use it.
pub fn find<'a>(want: &Target, all: &[&'a Target], claimed: &[&Target]) -> Option<&'a Target> {
    let Target::Monitor { name, x, y, w, h } = want else { return None };
    let score = |s: &Target| match s {
        Target::Monitor { name: n2, x: x2, y: y2, w: w2, h: h2 } => {
            let (n, p, s) = (n2 == name, (x2, y2) == (x, y), (w2, h2) == (w, h));
            // Another monitor never stands in for a missing one, even at the same place and size:
            // the output waits until its own monitor is back. Only monitors without a name match by place.
            if n { 4 + 2 * i32::from(p) + i32::from(s) } else if p && s && (name.is_empty() || n2.is_empty()) { 1 } else { 0 }
        }
        _ => 0,
    };
    all.iter().copied().filter(|&m| score(m) > 0 && (m == want || !claimed.contains(&m))).max_by_key(|&m| score(m))
}

/// Opens, moves and closes windows until they match the settings. Returns what could not be done.
pub fn sync(app: &AppHandle, outputs: &[Output]) -> Vec<String> {
    let windows = app.state::<Windows>();
    let mut state = windows.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let all = screens(app);
    let here = app.get_webview_window("main").and_then(|w| w.current_monitor().ok().flatten());
    let operator = here.and_then(|h| all.iter().find(|s| s.monitor.position() == h.position())).map(|s| &s.target);
    let monitors: Vec<&Target> = all.iter().map(|s| &s.target).collect();
    // Unplugging one of two equal projectors must not move its output onto the other one.
    let claimed: Vec<&Target> = outputs.iter().map(|o| &o.target).filter(|t| monitors.contains(t)).collect();
    let mut problems = vec![];
    let mut want: HashMap<u32, (Target, &Output)> = HashMap::new();
    for o in outputs {
        let target = match &o.target {
            Target::Off => continue,
            Target::Window => Target::Window,
            t => match find(t, &monitors, &claimed).cloned() {
                None => {
                    problems.push(format!("{}: its monitor is not connected.", o.name));
                    continue;
                }
                // Covering the operator's own screen would leave no way to control the app.
                Some(m) if Some(&m) == operator => {
                    problems.push(format!("{}: the PoPont window is on that monitor, so this output opened as a window.", o.name));
                    Target::Window
                }
                Some(m) => m,
            },
        };
        want.insert(o.id, (target, o));
    }
    state.open.retain(|id, (target, window)| {
        let keep = want.get(id).is_some_and(|(t, _)| t == target) && app.get_webview_window(window.label()).is_some();
        if !keep {
            let _ = window.destroy();
        }
        keep
    });
    for (id, (target, o)) in want {
        if let Some((_, w)) = state.open.get(&id) {
            let _ = w.set_title(&title(o));
            continue;
        }
        state.count += 1;
        match open(app, o, &target, all.iter().find(|s| s.target == target).map(|s| &s.monitor), state.count) {
            Ok(w) => drop(state.open.insert(id, (target, w))),
            Err(e) => problems.push(format!("{}: could not open the window ({e})", o.name)),
        }
    }
    problems
}

fn title(o: &Output) -> String {
    format!("PoPont – {}{}", if o.stage { "Stage Display: " } else { "" }, o.name)
}

fn open(app: &AppHandle, o: &Output, target: &Target, monitor: Option<&Monitor>, n: u32) -> tauri::Result<WebviewWindow> {
    let full = *target != Target::Window;
    let mut b = WebviewWindowBuilder::new(app, format!("out-{n}"), WebviewUrl::App("output.html".into()))
        .initialization_script(format!("window.OUTPUT = {}; window.FULL = {full};", o.id))
        .title(title(o))
        .decorations(false)
        .shadow(false)
        .resizable(!full)
        .focused(false)
        .visible(false)
        .accept_first_mouse(true)
        // A covered window must keep drawing: it may be captured or seen on a projector.
        .background_throttling(BackgroundThrottlingPolicy::Disabled)
        .inner_size(800.0, 800.0 * o.h as f64 / o.w as f64);
    if full {
        b = b.skip_taskbar(true).always_on_top(true);
    }
    let w = b.build()?;
    if let Some(m) = monitor.filter(|_| full) {
        // Size first: macOS grows a window from its lower left corner, which would move the top edge.
        w.set_size(*m.size())?;
        w.set_position(*m.position())?;
        #[cfg(target_os = "macos")]
        cover_screen(&w)?;
    }
    w.show()?;
    Ok(w)
}

/// Puts the window above the menu bar and on every Space. The system's own full-screen mode is
/// avoided on purpose: it animates, hides other screens' menu bars and ends when the user switches apps.
#[cfg(target_os = "macos")]
fn cover_screen(w: &WebviewWindow) -> tauri::Result<()> {
    use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior as Behavior};
    let window = w.clone();
    w.run_on_main_thread(move || {
        let Ok(ns) = window.ns_window() else { return };
        // SAFETY: `ns` is the NSWindow of `window`, which is alive here, and this runs on the main
        // thread. Tauri only hands out a raw pointer and has no call for a level above the menu bar.
        let ns = unsafe { &*(ns as *const NSWindow) };
        ns.setLevel(26); // the menu bar is 24
        ns.setCollectionBehavior(Behavior::CanJoinAllSpaces | Behavior::Stationary | Behavior::IgnoresCycle | Behavior::FullScreenAuxiliary);
    })
}

/// Double-click on a window output: full screen and back.
pub fn toggle_full(w: &WebviewWindow) {
    let full = w.is_fullscreen().unwrap_or(false);
    let _ = w.set_fullscreen(!full);
}

/// Brings the operator window forward and asks whether to close. Every way to quit ends here.
pub fn ask_to_quit(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = w.emit("menu", "quit");
    }
}

/// "Quit" in the Dock and logging out would otherwise end the app, and darken the projectors, without a question.
#[cfg(target_os = "macos")]
pub fn guard_system_quit(app: &AppHandle) {
    use objc2::runtime::{AnyObject, Imp, Sel};
    use objc2::{ffi, sel};
    static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
    extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: &AnyObject) -> usize {
        if let Some(app) = APP.get() {
            ask_to_quit(app);
        }
        0 // NSTerminateCancel
    }
    let _ = APP.set(app.clone());
    let Some(main) = objc2_foundation::MainThreadMarker::new() else { return };
    let ns_app = objc2_app_kit::NSApplication::sharedApplication(main);
    let Some(delegate) = ns_app.delegate() else { return };
    let class = AsRef::<AnyObject>::as_ref(&*delegate).class();
    // SAFETY: the function has the signature AppKit documents for applicationShouldTerminate:
    // (object, selector, object -> unsigned integer, "Q@:@"). It is added to the live delegate class
    // because Tauri has no event for this; if the class already has the method, nothing changes.
    unsafe {
        let function = std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> usize, Imp>(should_terminate);
        ffi::class_addMethod(std::ptr::from_ref(class).cast_mut(), sel!(applicationShouldTerminate:), function, c"Q@:@".as_ptr());
    }
    // AppKit looks at the delegate's methods only when it is set.
    ns_app.setDelegate(None);
    ns_app.setDelegate(Some(&delegate));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_monitor_never_takes_another_outputs_monitor() {
        let at = |x| Target::Monitor { name: "EPSON".into(), x, y: 0, w: 1920, h: 1080 };
        let (one, two) = (at(1000), at(3000));
        assert_eq!(find(&one, &[&two], &[]), Some(&two), "moved");
        assert_eq!(find(&one, &[&two], &[&two]), None, "the other projector is in use");
        assert_eq!(find(&two, &[&two], &[&two]), Some(&two), "two outputs may be set to one monitor");
        let laptop = Target::Monitor { name: "Built-in".into(), x: 0, y: 0, w: 1920, h: 1080 };
        let projector = Target::Monitor { name: "EPSON".into(), x: 0, y: 0, w: 1920, h: 1080 };
        assert_eq!(find(&projector, &[&laptop], &[]), None, "a different monitor at the same place and size is not the projector");
    }
}
