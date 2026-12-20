// Why148 desktop app v2: a native window around the Why148 website.
//
// - The website is the app. Website updates show up straight away, no new exe needed.
// - No tokens, keys or database addresses live in this app. It signs in through the website like a browser.
// - Frameless window with a custom top bar (drawn by src-tauri/src/inject.js), opens maximized,
//   stays hidden until the first page is ready, then fades in from dark.
// - Close button hides the window to the tray. Tray: Open / Reload / Check for updates /
//   Discord sign-in method / Start with Windows / Quit.
// - Discord sign-in, all three methods in ONE flow (switchable in the tray):
//     1. Inside this window  - Discord loads in the main window, the site redirects back.
//     2. Popup window        - DEFAULT. Discord opens in its own small window that shares the login
//                              cookies and closes itself when the site is reached again.
//     3. System browser      - opens BROWSER_LOGIN_PATH in your normal browser; the website must then
//                              redirect to why148://auth?code=... (see README, needs website support).
//   If the popup cannot be opened, the app falls back to method 1 by itself.
// - Links to other sites (Roblox, roblox:// join links, ...) open in your normal browser / the Roblox app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::PageLoadEvent,
    AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartExt};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_opener::OpenerExt;

// ---- change these lines if the website moves (also edit capabilities/site.json) ---------------
const SITE: &str = "https://zeehoodanticheatisasslmao-phi.vercel.app";
const SITE_HOST: &str = "zeehoodanticheatisasslmao-phi.vercel.app";
// --------------------------------------------------------------------------------------------

/// Page opened after the loading screen.
const START_PATH: &str = "/logs";
/// Method 3: page opened in the system browser. The website must finish the Discord login there and
/// redirect to  why148://auth?code=<one-time-code>
const BROWSER_LOGIN_PATH: &str = "/login?app=1";
/// Method 3: page inside the app that turns the one-time code into a session cookie.
const APP_AUTH_PATH: &str = "/auth/app";
/// The Discord popup closes itself only when it reaches this page (so "not whitelisted" messages stay readable).
const POPUP_DONE_PATH: &str = "/api/logs";
/// The local loading screen (Windows address of the bundled src/index.html).
const LOCAL_START: &str = "http://tauri.localhost/index.html";

/// "owner/repo" for the update button. GitHub Actions fills this in by itself (WHY148_REPO).
const REPO: &str = match option_env!("WHY148_REPO") {
    Some(r) => r,
    None => "",
};

const LOGIN_POPUP: u8 = 0; // default ("auto"): popup, falls back to inside
const LOGIN_INSIDE: u8 = 1;
const LOGIN_BROWSER: u8 = 2;

static LOGIN_MODE: AtomicU8 = AtomicU8::new(LOGIN_POPUP);
/// set when we want the next Discord navigation in the main window to go through untouched
static BYPASS: AtomicBool = AtomicBool::new(false);
/// the main window is shown only once
static SHOWN: AtomicBool = AtomicBool::new(false);
/// a version check is running
static UPDATE_BUSY: AtomicBool = AtomicBool::new(false);
/// last "update available" result (JSON), pushed again into every new page
static LAST_UPDATE: Mutex<String> = Mutex::new(String::new());
/// the page was told it is hidden / minimized
static PAUSED: AtomicBool = AtomicBool::new(false);

const POPUP: &str = "discord";

fn on_domain(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).map_or(false, |p| p.ends_with('.'))
}

// Hosts that may load INSIDE the app (needed for "Connect with Discord").
fn allowed_inside(url: &Url) -> bool {
    if matches!(url.scheme(), "tauri" | "about" | "data" | "blob") {
        return true;
    }
    let host = url.host_str().unwrap_or("");
    host == "tauri.localhost"
        || host == "localhost"
        || host == SITE_HOST
        || on_domain(host, "discord.com")
        || on_domain(host, "discordapp.com")
        || on_domain(host, "hcaptcha.com")
}

/// The Discord "authorize" page, the start of every Discord sign-in.
fn is_discord_auth(url: &Url) -> bool {
    let host = url.host_str().unwrap_or("");
    (on_domain(host, "discord.com") || on_domain(host, "discordapp.com"))
        && url.path().contains("oauth2/authorize")
}

fn open_external(app: &AppHandle, url: &str) {
    let _ = app.opener().open_url(url, None::<&str>);
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    set_paused(app, false);
}

/// Newest GitHub release, fetched with curl.exe (ships with Windows 10+). It is done here and not in the page,
/// because the website's CSP (connect-src 'self') stops the page from calling GitHub.
fn latest_release() -> Option<Value> {
    if !REPO.contains('/') {
        return None;
    }
    let url = format!("https://api.github.com/repos/{}/releases/latest", REPO);
    let mut cmd = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    cmd.args([
        "-sSL",
        "--max-time",
        "12",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: Why148-app",
        url.as_str(),
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no black console flash
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

fn version_parts(v: &str) -> Vec<u64> {
    v.trim_start_matches(['v', 'V'])
        .split('.')
        .map(|n| n.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0))
        .collect()
}

fn is_newer(a: &str, b: &str) -> bool {
    let (x, y) = (version_parts(a), version_parts(b));
    for i in 0..3 {
        let (p, q) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if p != q {
            return p > q;
        }
    }
    false
}

/// {"state":"available","tag":..,"url":..} | {"state":"ok"} | {"state":"error"}
fn check_latest() -> Value {
    let Some(rel) = latest_release() else { return json!({"state":"error"}) };
    let Some(tag) = rel.get("tag_name").and_then(|t| t.as_str()) else { return json!({"state":"error"}) };
    if !is_newer(tag, env!("CARGO_PKG_VERSION")) {
        return json!({"state":"ok"});
    }
    let installer = rel.get("assets").and_then(|a| a.as_array()).and_then(|list| {
        list.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?.to_lowercase();
            if name.ends_with("setup.exe") {
                a.get("browser_download_url")?.as_str()
            } else {
                None
            }
        })
    });
    let url = installer.or_else(|| rel.get("html_url").and_then(|u| u.as_str())).unwrap_or("");
    if !url.starts_with("https://github.com/") {
        return json!({"state":"error"});
    }
    json!({"state":"available","tag":tag,"url":url})
}

fn push_update(app: &AppHandle, v: &Value) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.eval(&format!("window.__WHY148_UPD_RESULT&&window.__WHY148_UPD_RESULT({});", v));
    }
}

/// every new page of the main window gets the "update available" state again
fn repush_update(app: &AppHandle) {
    let saved = LAST_UPDATE.lock().map(|g| g.clone()).unwrap_or_default();
    if !saved.is_empty() {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.eval(&format!("window.__WHY148_UPD_RESULT&&window.__WHY148_UPD_RESULT({});", saved));
        }
    }
}

fn run_update_check(app: &AppHandle, manual: bool) {
    if UPDATE_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if manual {
            push_update(&app, &json!({"state":"checking"}));
        }
        let mut res = check_latest();
        if res["state"] == "available" {
            if let Ok(mut g) = LAST_UPDATE.lock() {
                *g = res.to_string();
            }
        }
        res["manual"] = json!(manual);
        push_update(&app, &res);
        UPDATE_BUSY.store(false, Ordering::SeqCst);
    });
}

/// Tells the page it is hidden / minimized (or back), so it stops its timers and animations.
fn set_paused(app: &AppHandle, paused: bool) {
    PAUSED.store(paused, Ordering::SeqCst);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.eval(&format!("window.__WHY148_PAUSE&&window.__WHY148_PAUSE({});", paused));
    }
}

/// Dead-site watchdog: after a website page "finished", check that our script really runs in it.
/// If not, WebView2 is showing its raw error page, so go back to the local loading screen (offline + retry).
fn watchdog(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(3000));
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.eval(&format!("if(!window.__why148Injected){{location.replace({:?});}}", LOCAL_START));
        }
    });
}

/// First reveal of the main window (after the first page finished loading).
fn reveal(app: &AppHandle) {
    if !SHOWN.swap(true, Ordering::SeqCst) {
        show_main(app);
    }
}

fn go_main(app: &AppHandle, url: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.eval(&format!("window.location.href = {:?};", url));
    }
}

/// why148://auth?code=XYZ  ->  https://site/auth/app?code=XYZ
fn deep_link_target(raw: &str) -> Option<Url> {
    let u = Url::parse(raw).ok()?;
    if u.scheme() != "why148" {
        return None;
    }
    let code = u.query_pairs().find(|(k, _)| k == "code")?.1.into_owned();
    let mut target = Url::parse(SITE).ok()?;
    target.set_path(APP_AUTH_PATH);
    target.query_pairs_mut().append_pair("code", &code);
    Some(target)
}

fn handle_deep_link(app: &AppHandle, raw: &str) {
    if let Some(t) = deep_link_target(raw) {
        go_main(app, t.as_str());
        show_main(app);
    }
}

/// Method 2: Discord in its own window. Shares cookies with the main window, so when the site sets
/// the session cookie in the popup the main window is logged in too.
fn open_login_popup(app: &AppHandle, url: Url) {
    if let Some(w) = app.get_webview_window(POPUP) {
        let _ = w.eval(&format!("window.location.href = {:?};", url.as_str()));
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }

    let nav_app = app.clone();
    let built = WebviewWindowBuilder::new(app, POPUP, WebviewUrl::External(url.clone()))
        .title("Sign in with Discord")
        .inner_size(520.0, 760.0)
        .min_inner_size(360.0, 480.0)
        .center()
        .on_navigation(move |u| {
            if allowed_inside(u) {
                true
            } else {
                open_external(&nav_app, u.as_str());
                false
            }
        })
        .on_page_load(|win, payload| {
            // back on the website = the login finished: close the popup, refresh the main window
            if matches!(payload.event(), PageLoadEvent::Finished)
                && payload.url().host_str() == Some(SITE_HOST)
                && payload.url().path().starts_with(POPUP_DONE_PATH)
            {
                let h = win.app_handle().clone();
                std::thread::spawn(move || {
                    if let Some(p) = h.get_webview_window(POPUP) {
                        let _ = p.close();
                    }
                    go_main(&h, &format!("{}{}", SITE, START_PATH));
                    show_main(&h);
                });
            }
        })
        .build();

    if built.is_err() {
        // popup failed: fall back to method 1 (inside the main window)
        BYPASS.store(true, Ordering::SeqCst);
        go_main(app, url.as_str());
    }
}

fn default_size(app: &tauri::App) -> (f64, f64) {
    // window size after "restore down": 82% of the screen, so it fits tiny and huge screens alike
    if let Ok(Some(m)) = app.primary_monitor() {
        let s = m.scale_factor();
        let size = m.size();
        let w = size.width as f64 / s;
        let h = size.height as f64 / s;
        return ((w * 0.82).clamp(380.0, 1500.0), (h * 0.82).clamp(560.0, 1000.0));
    }
    (1200.0, 820.0)
}

fn main() {
    tauri::Builder::default()
        // a second launch just brings the running window to the front (must be the first plugin)
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        // started by Windows at login -> stay in the tray
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let start_hidden = std::env::args().any(|a| a == "--hidden");
            if start_hidden {
                SHOWN.store(true, Ordering::SeqCst);
            }

            // ---- deep links (method 3 comes back through here)
            #[cfg(any(windows, target_os = "linux"))]
            {
                let _ = app.deep_link().register_all();
            }
            let dl_handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for u in event.urls() {
                    handle_deep_link(&dl_handle, u.as_str());
                }
            });
            let launched_by_link = app
                .deep_link()
                .get_current()
                .ok()
                .flatten()
                .and_then(|urls| urls.into_iter().find_map(|u| deep_link_target(u.as_str())));

            // ---- what the page gets: site address, version, repo (for the update button)
            let init = format!(
                "window.__WHY148_SITE = {site:?};\
                 window.__WHY148 = {{ site: {site:?}, host: {host:?}, version: {ver:?}, repo: {repo:?}, debug: {dbg:?} }};\n{js}",
                site = SITE,
                host = SITE_HOST,
                ver = env!("CARGO_PKG_VERSION"),
                repo = REPO,
                dbg = cfg!(debug_assertions),
                js = include_str!("inject.js"),
            );

            let start = match launched_by_link {
                Some(u) => WebviewUrl::External(u),
                None => WebviewUrl::App("index.html".into()),
            };
            let (w, h) = default_size(app);

            let nav_handle = app.handle().clone();
            let load_handle = app.handle().clone();
            WebviewWindowBuilder::new(app, "main", start)
                .title("Why148")
                .decorations(false)
                .inner_size(w, h)
                .min_inner_size(360.0, 520.0)
                .center()
                .maximized(true)
                .visible(false) // shown after the first page is ready: no white flash
                .initialization_script(&init)
                .on_page_load(move |_win, payload| {
                    if matches!(payload.event(), PageLoadEvent::Finished) {
                        reveal(&load_handle);
                        // started hidden in the tray (--hidden): keep the page asleep
                        let visible = load_handle
                            .get_webview_window("main")
                            .and_then(|w| w.is_visible().ok())
                            .unwrap_or(true);
                        if !visible {
                            set_paused(&load_handle, true);
                        }
                        repush_update(&load_handle);
                        if payload.url().host_str() == Some(SITE_HOST) {
                            watchdog(&load_handle);
                        }
                    }
                })
                .on_navigation(move |url| {
                    // ---- why148://app/update-check: the Update button asks for a new version check.
                    // No IPC needed, so the website gets no extra power. The navigation itself is cancelled.
                    if url.scheme() == "why148" {
                        if url.host_str() == Some("app") && url.path() == "/update-check" {
                            run_update_check(&nav_handle, true);
                        }
                        return false;
                    }
                    // ---- one Discord flow, three methods
                    if is_discord_auth(url) {
                        if BYPASS.swap(false, Ordering::SeqCst) {
                            return true;
                        }
                        match LOGIN_MODE.load(Ordering::SeqCst) {
                            LOGIN_INSIDE => return true,
                            LOGIN_BROWSER => {
                                open_external(&nav_handle, &format!("{}{}", SITE, BROWSER_LOGIN_PATH));
                                return false;
                            }
                            _ => {
                                let h = nav_handle.clone();
                                let u = url.clone();
                                std::thread::spawn(move || open_login_popup(&h, u));
                                return false;
                            }
                        }
                    }
                    if allowed_inside(url) {
                        return true;
                    }
                    // anything else opens outside the app
                    open_external(&nav_handle, url.as_str());
                    false
                })
                .build()?;

            // safety net: never stay invisible if a page load event gets lost
            let safety = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(4000));
                reveal(&safety);
            });

            // ---- look for a new app version once per launch, a few seconds after start
            let upd_handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(5000));
                run_update_check(&upd_handle, false);
            });

            // ---- tray icon
            let open = MenuItem::with_id(app, "open", "Open Why148", true, None::<&str>)?;
            let reload = MenuItem::with_id(app, "reload", "Reload", true, None::<&str>)?;
            let update = MenuItem::with_id(app, "update", "Check for updates", true, None::<&str>)?;
            let m_popup = CheckMenuItem::with_id(app, "login_popup", "Popup window (default)", true, true, None::<&str>)?;
            let m_inside = CheckMenuItem::with_id(app, "login_inside", "Inside this window", true, false, None::<&str>)?;
            let m_browser = CheckMenuItem::with_id(app, "login_browser", "System browser (needs website support)", true, false, None::<&str>)?;
            let login = Submenu::with_items(app, "Discord sign-in", true, &[&m_popup, &m_inside, &m_browser])?;
            let auto_on = app.autolaunch().is_enabled().unwrap_or(false);
            let auto = CheckMenuItem::with_id(app, "autostart", "Start with Windows", true, auto_on, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &reload, &update, &login, &auto, &sep, &quit])?;

            let (c_popup, c_inside, c_browser) = (m_popup.clone(), m_inside.clone(), m_browser.clone());
            let mut tray = TrayIconBuilder::new()
                .tooltip("Why148")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| {
                    let pick = |mode: u8| {
                        LOGIN_MODE.store(mode, Ordering::SeqCst);
                        let _ = c_popup.set_checked(mode == LOGIN_POPUP);
                        let _ = c_inside.set_checked(mode == LOGIN_INSIDE);
                        let _ = c_browser.set_checked(mode == LOGIN_BROWSER);
                    };
                    match event.id.as_ref() {
                        "open" => show_main(app),
                        "reload" => {
                            go_main(app, &format!("{}{}", SITE, START_PATH));
                            show_main(app);
                        }
                        "update" => {
                            run_update_check(app, true);
                            show_main(app);
                        }
                        "login_popup" => pick(LOGIN_POPUP),
                        "login_inside" => pick(LOGIN_INSIDE),
                        "login_browser" => pick(LOGIN_BROWSER),
                        "autostart" => {
                            let al = app.autolaunch();
                            if al.is_enabled().unwrap_or(false) {
                                let _ = al.disable();
                            } else {
                                let _ = al.enable();
                            }
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        // the X button hides the main window to the tray instead of quitting (the sign-in popup closes normally)
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = window.hide();
                        set_paused(window.app_handle(), true);
                    }
                    // minimized -> the page sleeps; restored -> it wakes up
                    WindowEvent::Resized(_) => {
                        let min = window.is_minimized().unwrap_or(false);
                        if min != PAUSED.load(Ordering::SeqCst) && (min || window.is_visible().unwrap_or(true)) {
                            set_paused(window.app_handle(), min);
                        }
                    }
                    _ => {}
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("Why148 failed to start");
}
