// Why148 desktop app: a small native window around the Why148 website.
//
// - The website is the app. Every website update shows up in the app straight away, no new exe needed.
// - No tokens, keys or database addresses live in this app. It signs in through the website like a browser.
// - Close button hides the window to the tray. Right click the tray icon for Open / Reload / Start with Windows / Quit.
// - Links to other sites (Roblox, roblox:// join links, ...) open in your normal browser / the Roblox app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartExt};
use tauri_plugin_opener::OpenerExt;

// ---- change these two lines if the website moves ------------------------------------------
const SITE: &str = "https://zeehoodanticheatisasslmao-phi.vercel.app";
const SITE_HOST: &str = "zeehoodanticheatisasslmao-phi.vercel.app";
// --------------------------------------------------------------------------------------------

// Hosts that may load INSIDE the app (needed for "Connect with Discord").
fn allowed_inside(url: &tauri::Url) -> bool {
    let scheme = url.scheme();
    if matches!(scheme, "tauri" | "about" | "data" | "blob") {
        return true;
    }
    let host = url.host_str().unwrap_or("");
    host == "tauri.localhost"
        || host == "localhost"
        || host == SITE_HOST
        || host == "discord.com"
        || host.ends_with(".discord.com")
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    tauri::Builder::default()
        // a second launch just brings the running window to the front
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // The page gets the site address and a tiny fix so "open in a new tab" links work.
            let init = format!(
                "window.__WHY148_SITE = {site:?};\
                 (function(){{\
                   window.open = function(u){{ if (u) {{ location.href = u; }} return null; }};\
                   document.addEventListener('click', function(e){{\
                     var a = e.target && e.target.closest ? e.target.closest('a[target=_blank]') : null;\
                     if (a && a.href) {{ e.preventDefault(); location.href = a.href; }}\
                   }}, true);\
                 }})();",
                site = SITE
            );

            let handle = app.handle().clone();
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Why148")
                .inner_size(1200.0, 820.0)
                .min_inner_size(380.0, 560.0)
                .initialization_script(&init)
                .on_navigation(move |url| {
                    if allowed_inside(url) {
                        return true;
                    }
                    // anything else opens outside the app
                    let _ = handle.opener().open_url(url.as_str(), None::<&str>);
                    false
                })
                .build()?;

            // ---- tray icon
            let open = MenuItem::with_id(app, "open", "Open Why148", true, None::<&str>)?;
            let reload = MenuItem::with_id(app, "reload", "Reload", true, None::<&str>)?;
            let auto_on = app.autolaunch().is_enabled().unwrap_or(false);
            let auto = CheckMenuItem::with_id(app, "autostart", "Start with Windows", true, auto_on, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &reload, &auto, &sep, &quit])?;

            let mut tray = TrayIconBuilder::new()
                .tooltip("Why148")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main(app),
                    "reload" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.eval(&format!("window.location.href = {:?};", format!("{}/logs", SITE)));
                        }
                        show_main(app);
                    }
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
        // the X button hides the window to the tray instead of quitting
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("Why148 failed to start");
}
