# Why148 desktop app

A small Windows app (Tauri + Rust) that opens the Why148 website in its own window.
GitHub builds the `.exe` for you. Nothing secret is inside it: no bot token, no database keys, no `reportKey`.
It signs in through the website exactly like a browser does, and the whitelist is still checked by the server.

Because the app just loads the website, **every website update shows up in the app right away**. You only
rebuild the exe when you change this repo (icon, tray menu, site address).

## Get the exe (GitHub builds it)

1. Create a new GitHub repository and upload everything in this folder (on the repo page: **Add file -> Upload files**,
   drag the folders in, then **Commit changes**). The branch must be `main`.
2. Open the **Actions** tab. A build called "Build Why148" starts by itself.
3. After about 5-8 minutes, open the **Releases** page (right side of the repo). You get:
   - `Why148-Setup.exe`: installer (recommended)
   - `Why148-portable.exe`: runs without installing

Every later commit to `main` builds a new release automatically (v1.0.1, v1.0.2, ...). No git commands needed.
You can also run **Actions -> Build Why148 -> Run workflow** to get the exe as a download on that run, without a release.

## What the app does

- Own window, remembers your login (the 7 day session) between launches.
- Close button hides it to the **tray**. Tray menu: Open, Reload, Start with Windows, Quit.
- Only one copy can run; opening it again brings the window to the front.
- Links to other sites (Roblox pages, `roblox://` join links) open in your normal browser / Roblox.
  "Connect with Discord" stays inside the app.
- If the site can't be reached, a retry screen is shown instead of a blank page.

## Change things

| What | Where |
|---|---|
| Website address | `SITE` and `SITE_HOST` at the top of `src-tauri/src/main.rs` |
| App icon | already your chrome W. To change it, replace `app-icon.png` (1024x1024), run `npm install && npm run icon` and commit `src-tauri/icons/` |
| Window size / name | `src-tauri/src/main.rs` (`inner_size`, `title`) |
| Start screen look | `src/index.html` (logo is `src/logo.png`) |

## Run it on your own PC (optional)

Install Rust and Node, then `npm install` and `npm run dev`.

## Notes

- Windows SmartScreen may say "unknown publisher" because the exe is not code-signed. Click **More info -> Run anyway**.
- Windows 10/11 already include WebView2, which the app uses. The installer fetches it if it is missing.
- Keep your bot/website repo (with `config.js`) private. This repo contains nothing secret, so it can be public.
