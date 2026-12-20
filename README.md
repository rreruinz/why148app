# Why148 desktop app (v2)

A small Windows app (Tauri + Rust) that opens the Why148 website in its own window.
GitHub builds the `.exe` for you. Nothing secret is inside it: no bot token, no database keys, no `reportKey`.
The whitelist is still checked by the server.

## Get the exe (GitHub builds it)

1. Upload everything in this folder to your repo (branch `main`). Replace the old files, keep your `src-tauri/icons/` folder.
   You can delete the old `src-tauri/Cargo.lock`; it is rebuilt automatically.
2. **Actions** tab -> "Build Why148" starts by itself (5-8 minutes).
3. **Releases** page -> `Why148-Setup.exe` (installer) and `Why148-portable.exe`.

Every commit to `main` makes a new release (v1.0.N). The version number is written into the app, which is how the
**Update** button knows a newer release exists. (The repo must be public for the update check; a private repo just reloads.)

## What is new in v2

| Feature | How it works |
|---|---|
| Custom top bar | Frameless window; `src-tauri/src/inject.js` draws the bar on every page: drag area, back, reload, Update, minimize / maximize / hide-to-tray |
| Drag bars | Drag the bar to move the window, double click to maximize / restore. Window edges still resize |
| Maximized on launch | Window opens maximized, hidden until the first page is ready (no white flash) |
| Dark fade-in | Every page fades in from dark and fades out when you leave it; spinner + progress line on slow loads |
| Loading page | `src/index.html`: animated logo, offline detection, automatic retry, Try again button |
| Update button | Checks the latest GitHub release. Pulses when new; click downloads `Why148-Setup.exe`. If up to date it hard-refreshes the website. Checked once per launch + tray "Check for updates" |
| Any resolution | Restore size = 82% of your screen; min size 360x520; top bar collapses on narrow windows; **Ctrl +/-/0** and **Ctrl+wheel** zoom (remembered); **F11** full screen |
| Faster start | Window shows only after the first page, single light probe request (`/favicon.ico`) instead of two page loads, early `preconnect` |
| Start with Windows | Now starts hidden in the tray (`--hidden`) |

### Discord sign-in: three methods in one flow (tray -> Discord sign-in)

1. **Inside this window**: Discord loads in the main window and the site redirects back.
2. **Popup window (default)**: the Discord page opens in its own window that shares the login cookies and closes
   itself when the site is reached again, then the main window reloads. If the popup can't open, the app uses method 1.
3. **System browser**: opens `SITE + BROWSER_LOGIN_PATH` (`/login?app=1`) in your normal browser. **Needs website support:**
   after the Discord login the website must redirect to `why148://auth?code=<one-time-code>` and serve `/auth/app?code=...`,
   which swaps the code for the session cookie. The app side (protocol registration, single instance hand-over,
   forwarding to `/auth/app`) is done. Names are the `BROWSER_LOGIN_PATH` / `APP_AUTH_PATH` constants in `main.rs`.

### Notes for the website

- The page is pushed down by the top bar (`html.why148-app`, CSS variable `--app-top: 38px`). Fixed / sticky headers
  at `top:0` are moved below the bar automatically; for exact control use `top: var(--app-top, 0px)`.
- The website can only use the window buttons and zoom (`src-tauri/capabilities/site.json`), nothing else of the app.
- If the website moves, change `SITE` / `SITE_HOST` in `main.rs` **and** the URL in `capabilities/site.json`.

## Change things

| What | Where |
|---|---|
| Website address | `SITE`, `SITE_HOST` in `src-tauri/src/main.rs` + `capabilities/site.json` |
| Start page | `START_PATH` in `main.rs` |
| Top bar look / buttons | `src-tauri/src/inject.js` |
| Loading screen | `src/index.html` |
| App icon | replace `app-icon.png` (1024x1024), `npm install && npm run icon`, commit `src-tauri/icons/` |

## Run it on your own PC (optional)

Install Rust and Node, then `npm install` and `npm run dev`.

## Notes

- Windows SmartScreen may say "unknown publisher" because the exe is not code-signed: **More info -> Run anyway**.
- The update button downloads the installer in your browser; run it to update (settings and login stay).
