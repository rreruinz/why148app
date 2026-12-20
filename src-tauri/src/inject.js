// Injected into EVERY page of the main window (loading screen, website, Discord in method 1).
// Draws: dark fade-in, custom top bar (drag area, window buttons, update button), page-leave fade,
// zoom shortcuts. Runs inside a shadow root so the website's CSS can not touch it.
// window.__WHY148 = { site, host, version, repo } is added in front of this file by main.rs.
(function () {
  "use strict";
  if (window.top !== window) return;
  if (window.__why148Injected) return;
  window.__why148Injected = true;

  // ---------- sleep mode (window hidden to tray / minimized) ----------
  // main.rs calls window.__WHY148_PAUSE(true|false). While asleep: the site's long timers do not run
  // (setInterval ticks are skipped, setTimeout >= 1s is held until wake-up), animations and blurs stop,
  // and document.hidden / visibilityState report "hidden" so the site's own guards work too.
  var paused = false, deferred = [], skipUntil = 0;
  var _st = window.setTimeout, _si = window.setInterval;
  window.setInterval = function (fn, ms) {
    if (typeof fn !== "function") return _si.apply(window, arguments);
    var args = Array.prototype.slice.call(arguments, 2);
    return _si.call(window, function () { if (!paused) fn.apply(window, args); }, ms);
  };
  window.setTimeout = function (fn, ms) {
    if (typeof fn !== "function" || !(Number(ms) >= 1000)) return _st.apply(window, arguments);
    var args = Array.prototype.slice.call(arguments, 2);
    return _st.call(window, function () {
      if (paused) { deferred.push([fn, args]); return; }
      fn.apply(window, args);
    }, ms);
  };
  var hiddenGet = null, visGet = null;
  try {
    hiddenGet = Object.getOwnPropertyDescriptor(Document.prototype, "hidden").get;
    visGet = Object.getOwnPropertyDescriptor(Document.prototype, "visibilityState").get;
    Object.defineProperty(document, "hidden", { configurable: true, get: function () { return paused || hiddenGet.call(document); } });
    Object.defineProperty(document, "visibilityState", { configurable: true, get: function () { return paused ? "hidden" : visGet.call(document); } });
  } catch (e) {}

  var C = window.__WHY148 || {};
  var SITE = String(C.site || "").replace(/\/+$/, "");
  var BAR = 38; // px, height of the top bar
  var h = location.hostname;
  var onSite = h === C.host;
  var onLocal = h === "tauri.localhost" || h === "localhost" || location.protocol === "tauri:";
  var canIpc = onSite || onLocal; // only these two may use the window buttons (see capabilities/)

  // ---------- helpers ----------
  function inv(cmd, args) {
    var i = window.__TAURI_INTERNALS__;
    if (!i || !i.invoke) return Promise.reject(new Error("no ipc"));
    try { return Promise.resolve(i.invoke(cmd, args || {})); } catch (e) { return Promise.reject(e); }
  }
  function whenRoot(fn) {
    if (document.documentElement) return fn();
    var mo = new MutationObserver(function () {
      if (document.documentElement) { mo.disconnect(); fn(); }
    });
    mo.observe(document, { childList: true });
  }
  function store(k, v) { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch (e) {} return null; }
  function sstore(k, v) { try { if (v === undefined) return sessionStorage.getItem(k); sessionStorage.setItem(k, v); } catch (e) {} return null; }

  // ---------- "open in new tab" links stay in this window ----------
  function isInside(href) {
    try {
      var u = new URL(href, location.href);
      return (u.protocol === "http:" || u.protocol === "https:") &&
        (u.hostname === C.host || u.hostname === h || /(^|\.)discord\.com$/.test(u.hostname));
    } catch (e) { return false; }
  }
  window.open = function (u) {
    if (u) { u = String(u); if (!isInside(u)) skipUntil = Date.now() + 900; location.href = u; }
    return null;
  };
  // Bubble phase on window = LAST in line. If the site's own handler already took the click
  // (e.g. the "redirecting you to Roblox" popup calls preventDefault), we leave it alone.
  window.addEventListener("click", function (e) {
    if (e.defaultPrevented) return;
    var a = e.target && e.target.closest ? e.target.closest("a[target=_blank]") : null;
    if (a && a.href) {
      e.preventDefault();
      if (!isInside(a.href)) skipUntil = Date.now() + 900;
      location.href = a.href;
    }
  }, false);

  // ---------- page CSS (push the page below the bar) ----------
  var pageCss = document.createElement("style");
  pageCss.textContent =
    "html.why148-app{padding-top:" + BAR + "px!important;--app-top:" + BAR + "px;background:#131315}" +
    "html.why148-app body{min-height:calc(100vh - " + BAR + "px)}" +
    "html.why148-app.why148-fs{padding-top:0!important;--app-top:0px}" +
    "html.why148-app .drawer{top:var(--app-top,38px)!important;bottom:0!important;height:auto!important;max-height:none!important}" +
    "html.why148-paused *,html.why148-paused *::before,html.why148-paused *::after{animation-play-state:paused!important;" +
    "  -webkit-backdrop-filter:none!important;backdrop-filter:none!important}" +
    "html.why148-app{scrollbar-color:#3a3a42 #131315;scrollbar-width:thin}";

  // ---------- UI (shadow DOM) ----------
  var CSS =
    ":host{all:initial}*{box-sizing:border-box}" +
    ".fade{position:fixed;inset:0;background:#131315;opacity:1;pointer-events:none;z-index:1;" +
    "  transition:opacity .55s cubic-bezier(.2,.7,.2,1)}" +
    ".fade.out{opacity:0}" +
    ".fade.leave{opacity:1;transition-duration:.2s;pointer-events:auto}" +
    ".spin{position:fixed;left:50%;top:50%;width:34px;height:34px;margin:-17px 0 0 -17px;border-radius:50%;" +
    "  border:3px solid rgba(255,255,255,.12);border-top-color:#fff;opacity:0;z-index:2;pointer-events:none;" +
    "  transition:opacity .25s .35s;animation:rot .8s linear infinite}" +
    ".spin.on{opacity:1}" +
    ".prog{position:fixed;left:0;top:" + BAR + "px;height:2px;width:0;z-index:4;background:linear-gradient(90deg,transparent,#fff);" +
    "  opacity:0;pointer-events:none}" +
    ".prog.on{opacity:1;animation:prog 2.2s cubic-bezier(.1,.7,.2,1) forwards}" +
    ".bar{position:fixed;top:0;left:0;right:0;height:" + BAR + "px;display:flex;align-items:stretch;z-index:3;" +
    "  background:rgba(19,19,21,.9);-webkit-backdrop-filter:blur(14px);backdrop-filter:blur(14px);" +
    "  border-bottom:1px solid rgba(255,255,255,.07);color:#f4f4f6;pointer-events:auto;user-select:none;-webkit-user-select:none;" +
    "  font:13px/1 system-ui,'Segoe UI',Roboto,Arial,sans-serif;transform:translateY(-100%);" +
    "  animation:drop .55s .12s cubic-bezier(.2,.7,.2,1) forwards}" +
    ".bar.hide{display:none}" +
    ".drag{flex:1;min-width:40px;display:flex;align-items:center;gap:6px;padding-left:12px;cursor:default}" +
    ".brand{font-weight:800;letter-spacing:.14em;text-transform:uppercase;font-size:12px;margin-right:8px;" +
    "  background:linear-gradient(90deg,#fff,#8b8b95 60%,#fff);background-size:200% 100%;-webkit-background-clip:text;" +
    "  background-clip:text;color:transparent;animation:shine 6s linear infinite;white-space:nowrap}" +
    ".brand b{font-weight:800;opacity:.7}" +
    "button{all:unset;box-sizing:border-box;display:inline-flex;align-items:center;justify-content:center;gap:7px;" +
    "  cursor:pointer;color:#cfcfd6;transition:background .15s,color .15s,transform .12s;-webkit-app-region:no-drag}" +
    "button:focus-visible{outline:2px solid rgba(255,255,255,.5);outline-offset:-2px}" +
    ".tool{height:26px;min-width:28px;padding:0 8px;border-radius:8px}" +
    ".tool:hover{background:rgba(255,255,255,.09);color:#fff}" +
    ".tool:active{transform:scale(.94)}" +
    ".tool svg,.win svg{width:15px;height:15px;stroke:currentColor;fill:none;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}" +
    ".upd{border:1px solid rgba(255,255,255,.12);padding:0 11px;font-weight:600;font-size:12px}" +
    ".upd.checking svg{animation:rot .8s linear infinite}" +
    ".upd.available{background:#fff;color:#0f0f11;border-color:#fff;animation:pulse 1.8s ease-in-out infinite}" +
    ".upd.available:hover{background:#e9e9ee;color:#0f0f11}" +
    ".upd.ok{color:#8ee0a4;border-color:rgba(142,224,164,.35)}" +
    ".wins{display:flex;align-items:stretch;margin-left:6px}" +
    ".win{width:46px;display:inline-flex;align-items:center;justify-content:center;border-radius:0;color:#cfcfd6}" +
    ".win:hover{background:rgba(255,255,255,.09);color:#fff}" +
    ".win.x:hover{background:#e5384a;color:#fff}" +
    ".win:active{filter:brightness(.85)}" +
    ".toast{position:fixed;left:50%;bottom:26px;transform:translate(-50%,16px);padding:8px 16px;border-radius:999px;" +
    "  background:rgba(35,35,40,.95);color:#fff;font:600 13px system-ui,'Segoe UI',sans-serif;opacity:0;z-index:5;" +
    "  pointer-events:none;transition:opacity .2s,transform .25s cubic-bezier(.2,.7,.2,1)}" +
    ".toast.on{opacity:1;transform:translate(-50%,0)}" +
    ":host(.paused) *{animation-play-state:paused!important}" +
    ":host(.paused) .bar{-webkit-backdrop-filter:none;backdrop-filter:none}" +
    "@keyframes drop{to{transform:none}}" +
    "@keyframes rot{to{transform:rotate(360deg)}}" +
    "@keyframes shine{to{background-position:-200% 0}}" +
    "@keyframes prog{0%{width:0}60%{width:70%}100%{width:92%}}" +
    "@keyframes pulse{50%{box-shadow:0 0 0 5px rgba(255,255,255,.14)}}" +
    "@media (max-width:640px){.lbl,.brand b{display:none}.win{width:40px}.upd{padding:0 8px}}" +
    "@media (max-width:420px){.brand{display:none}.drag{padding-left:6px}}" +
    "@media (prefers-reduced-motion:reduce){*{animation-duration:.01ms!important;transition-duration:.01ms!important}}";

  var ICON = {
    back: '<svg viewBox="0 0 24 24"><path d="M15 5l-7 7 7 7"/></svg>',
    reload: '<svg viewBox="0 0 24 24"><path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/></svg>',
    update: '<svg viewBox="0 0 24 24"><path d="M12 4v11"/><path d="M7 11l5 5 5-5"/><path d="M5 20h14"/></svg>',
    min: '<svg viewBox="0 0 24 24"><path d="M5 12h14"/></svg>',
    max: '<svg viewBox="0 0 24 24"><rect x="5.5" y="5.5" width="13" height="13" rx="1.5"/></svg>',
    restore: '<svg viewBox="0 0 24 24"><rect x="4.5" y="8.5" width="11" height="11" rx="1.5"/><path d="M9 8.5V6.5a1.5 1.5 0 0 1 1.5-1.5h8A1.5 1.5 0 0 1 20 6.5v8a1.5 1.5 0 0 1-1.5 1.5h-3"/></svg>',
    close: '<svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg>'
  };

  var ui = {};
  function build() {
    var host = document.createElement("div");
    host.id = "why148-ui";
    host.style.cssText = "all:initial;position:fixed;top:0;left:0;width:0;height:0;z-index:2147483647;";
    var s = host.attachShadow({ mode: "open" });
    var controls = canIpc
      ? '<div class="wins">' +
        '<button class="win" id="min" title="Minimize" aria-label="Minimize">' + ICON.min + "</button>" +
        '<button class="win" id="max" title="Maximize" aria-label="Maximize">' + ICON.max + "</button>" +
        '<button class="win x" id="close" title="Hide to tray" aria-label="Hide to tray">' + ICON.close + "</button></div>"
      : "";
    var tools = canIpc
      ? '<button class="tool" id="back" title="Back" aria-label="Back">' + ICON.back + "</button>" +
        '<button class="tool" id="reload" title="Reload" aria-label="Reload">' + ICON.reload + "</button>" +
        '<button class="tool upd" id="upd" title="Check for updates">' + ICON.update + '<span class="lbl" id="updl">Update</span></button>'
      : '<button class="tool upd" id="home" title="Back to Why148">' + ICON.back + '<span class="lbl">Back to Why148</span></button>';
    s.innerHTML =
      "<style>" + CSS + "</style>" +
      '<div class="fade" id="fade"></div><div class="spin" id="spin"></div><div class="prog" id="prog"></div>' +
      '<div class="bar" id="bar"><div class="drag" id="drag"><span class="brand">why<b>148</b></span>' + tools + "</div>" + controls + "</div>" +
      '<div class="toast" id="toast"></div>';
    ["fade", "spin", "prog", "bar", "drag", "min", "max", "close", "back", "reload", "upd", "updl", "home", "toast"].forEach(function (id) {
      ui[id] = s.getElementById(id);
    });
    ui.host = host;
    document.documentElement.appendChild(host);
    return host;
  }

  function toast(text) {
    if (!ui.toast) return;
    ui.toast.textContent = text;
    ui.toast.classList.add("on");
    clearTimeout(toast.t);
    toast.t = setTimeout(function () { ui.toast.classList.remove("on"); }, 1100);
  }

  // ---------- window buttons ----------
  var maximized = true, fullscreen = false;
  function syncMax() {
    inv("plugin:window|is_maximized").then(function (m) {
      maximized = !!m;
      if (ui.max) {
        ui.max.innerHTML = maximized ? ICON.restore : ICON.max;
        ui.max.title = ui.max.ariaLabel = maximized ? "Restore" : "Maximize";
      }
    }).catch(function () {});
  }
  function toggleMax() { inv("plugin:window|toggle_maximize").then(syncMax).catch(function () {}); }
  function setFullscreen(on) {
    inv("plugin:window|set_fullscreen", { value: on }).then(function () {
      fullscreen = on;
      document.documentElement.classList.toggle("why148-fs", on);
      if (ui.bar) ui.bar.classList.toggle("hide", on);
    }).catch(function () {});
  }

  function wireWindow() {
    // custom drag bar: drag to move, double click to maximize / restore
    ui.drag.addEventListener("mousedown", function (e) {
      if (e.button !== 0 || e.target.closest("button")) return;
      if (e.detail === 2) { toggleMax(); return; }
      inv("plugin:window|start_dragging").catch(function () {});
    });
    ui.min.addEventListener("click", function () { inv("plugin:window|minimize").catch(function () {}); });
    ui.max.addEventListener("click", toggleMax);
    ui.close.addEventListener("click", function () { setPaused(true); inv("plugin:window|hide").catch(function () { setPaused(false); }); });
    window.addEventListener("resize", function () { clearTimeout(wireWindow.t); wireWindow.t = setTimeout(syncMax, 120); });
    syncMax();
  }

  // ---------- update button ----------
  // The version check runs in Rust (main.rs, curl.exe -> GitHub), because the site's CSP blocks calls to GitHub.
  // Rust pushes the result into window.__WHY148_UPD_RESULT. A click asks Rust to check again by navigating to
  // why148://app/update-check (main.rs cancels that navigation and starts the check; no IPC needed).
  var upd = { state: "idle", url: null, tag: null, t: null };
  function setUpd(state, label) {
    upd.state = state;
    if (!ui.upd) return;
    ui.upd.className = "tool upd" + (state === "idle" ? "" : " " + state);
    ui.updl.textContent = label || { idle: "Update", checking: "Checking...", available: "Update " + (upd.tag || ""), ok: "Up to date" }[state];
  }
  function hardReload() {
    function go() { location.reload(); }
    try {
      var p = window.caches ? caches.keys().then(function (k) { return Promise.all(k.map(function (x) { return caches.delete(x); })); }) : Promise.resolve();
      p.then(go, go);
    } catch (e) { go(); }
  }
  window.__WHY148_UPD_RESULT = function (r) {
    if (!r) return;
    clearTimeout(upd.t);
    if (r.state === "checking") { setUpd("checking"); return; }
    if (r.state === "available" && r.url) {
      upd.tag = r.tag; upd.url = r.url;
      setUpd("available");
      if (r.manual || sstore("why148_upd_toast") !== r.tag) { sstore("why148_upd_toast", r.tag); toast("New version " + r.tag + " is ready"); }
    } else if (r.state === "ok") {
      setUpd("ok");
      setTimeout(function () { if (upd.state === "ok") setUpd("idle"); }, 2600);
      if (r.manual) hardReload(); // up to date: the website part is refreshed instead
    } else {
      setUpd("idle");
      if (r.manual) hardReload();
    }
  };
  window.__WHY148_UPDATE = function () {
    if (upd.state === "available" && upd.url) { skipUntil = Date.now() + 900; location.href = upd.url; return; }
    if (upd.state === "checking") return;
    setUpd("checking");
    skipUntil = Date.now() + 900;
    location.href = "why148://app/update-check";
    upd.t = _st.call(window, function () { if (upd.state === "checking") { setUpd("idle"); hardReload(); } }, 15000);
  };

  // ---------- wake / sleep ----------
  function setPaused(p) {
    p = !!p;
    if (p === paused) return;
    paused = p;
    var root = document.documentElement;
    if (root) root.classList.toggle("why148-paused", p);
    if (ui.host) ui.host.classList.toggle("paused", p);
    if (!p) {
      var d = deferred; deferred = [];
      d.forEach(function (x) { try { x[0].apply(window, x[1]); } catch (e) {} });
      nudgeAll();
    }
    try { document.dispatchEvent(new Event("visibilitychange")); } catch (e) {}
    if (!p) { try { window.dispatchEvent(new Event("focus")); } catch (e) {} }
  }
  window.__WHY148_PAUSE = setPaused;
  // if WebView2 reports hidden by itself, follow it (our own synthetic events are not trusted, so they are ignored)
  document.addEventListener("visibilitychange", function (e) {
    if (e.isTrusted && hiddenGet) setPaused(hiddenGet.call(document));
  });

  // ---------- release build: no browser leftovers ----------
  function lockDown() {
    document.addEventListener("contextmenu", function (e) {
      if (!(e.target && e.target.closest && e.target.closest("input,textarea,[contenteditable='true']"))) e.preventDefault();
    }, true);
    window.addEventListener("keydown", function (e) {
      var k = String(e.key || "").toLowerCase(), c = e.ctrlKey || e.metaKey;
      if (k === "f12" || (c && e.shiftKey && (k === "i" || k === "j" || k === "c")) || (c && (k === "u" || k === "p" || k === "s"))) {
        e.preventDefault(); e.stopPropagation();
      }
    }, true);
    // a file dropped on the window must not navigate away
    ["dragover", "drop"].forEach(function (t) {
      window.addEventListener(t, function (e) {
        var types = e.dataTransfer && e.dataTransfer.types;
        if (types && Array.prototype.indexOf.call(types, "Files") >= 0) e.preventDefault();
      }, true);
    });
  }

  // ---------- zoom (fits any screen): Ctrl +, Ctrl -, Ctrl 0, Ctrl + wheel ----------
  var zoom = parseFloat(store("why148_zoom")) || 1;
  function setZoom(z, silent) {
    zoom = Math.min(2, Math.max(0.5, Math.round(z * 100) / 100));
    store("why148_zoom", String(zoom));
    inv("plugin:webview|set_webview_zoom", { value: zoom }).catch(function () {});
    if (!silent) toast(Math.round(zoom * 100) + "%");
  }

  function wireKeys() {
    window.addEventListener("keydown", function (e) {
      var k = e.key;
      if (e.ctrlKey && (k === "=" || k === "+")) { e.preventDefault(); setZoom(zoom + 0.1); }
      else if (e.ctrlKey && (k === "-" || k === "_")) { e.preventDefault(); setZoom(zoom - 0.1); }
      else if (e.ctrlKey && k === "0") { e.preventDefault(); setZoom(1); }
      else if (k === "F11") { e.preventDefault(); setFullscreen(!fullscreen); }
      else if (k === "Escape" && fullscreen) { setFullscreen(false); }
      else if (k === "F5" || (e.ctrlKey && (k === "r" || k === "R"))) { e.preventDefault(); hardReload(); }
      else if (e.altKey && k === "ArrowLeft") { history.back(); }
    }, true);
    window.addEventListener("wheel", function (e) {
      if (!e.ctrlKey) return;
      e.preventDefault();
      setZoom(zoom + (e.deltaY < 0 ? 0.1 : -0.1));
    }, { passive: false, capture: true });
  }

  // ---------- keep fixed / sticky top headers of the site below the bar ----------
  // Only NEW nodes are looked at (depth 1-3 under <body>), so the site's 1-second re-render costs almost nothing.
  function bodyDepth(el) {
    var d = 0;
    while (el && el !== document.body) { el = el.parentNode; if (++d > 3) return 99; }
    return el ? d : 99;
  }
  function nudgeOne(el) {
    if (el.__w148) return;
    var cs = getComputedStyle(el);
    if ((cs.position === "fixed" || cs.position === "sticky") && cs.top === "0px" && el.offsetHeight < 220) {
      el.__w148 = 1;
      el.style.setProperty("top", "var(--app-top," + BAR + "px)", "important");
    }
  }
  function scan(el, d) {
    if (!el || el.nodeType !== 1 || d > 3) return;
    nudgeOne(el);
    var c = el.children;
    for (var i = 0; i < c.length && i < 60 && d < 3; i++) scan(c[i], d + 1);
  }
  function nudgeAll() {
    if (!document.body) return;
    var c = document.body.children;
    for (var i = 0; i < c.length && i < 120; i++) scan(c[i], 1);
  }
  function watchLayout() {
    new MutationObserver(function (recs) {
      if (paused) return;
      for (var i = 0; i < recs.length; i++) {
        var add = recs[i].addedNodes;
        for (var j = 0; j < add.length; j++) {
          var d = add[j].nodeType === 1 ? bodyDepth(add[j]) : 99;
          if (d <= 3) scan(add[j], d);
        }
      }
    }).observe(document.body, { childList: true, subtree: true });
    nudgeAll();
    window.addEventListener("load", nudgeAll);
  }

  // ---------- fade in / leave ----------
  function fadeIn() {
    // two frames so the dark layer is painted before it starts to fade
    requestAnimationFrame(function () { requestAnimationFrame(function () { ui.fade.classList.add("out"); }); });
    setTimeout(function () { ui.fade.style.display = "none"; }, 1200);
  }
  var leaveTimer = null;
  function unleave() {
    // the navigation was cancelled (link opened outside the app, Discord popup): show the page again
    if (!ui.fade) return;
    ui.fade.classList.remove("leave");
    ui.fade.classList.add("out");
    ui.spin.classList.remove("on");
    ui.prog.classList.remove("on");
  }
  function leaving() {
    if (!ui.fade || Date.now() < skipUntil) return;
    clearTimeout(leaveTimer);
    leaveTimer = setTimeout(unleave, 1600);
    ui.fade.style.display = "";
    ui.fade.classList.remove("out");
    ui.fade.classList.add("leave");
    ui.spin.classList.add("on");
    ui.prog.classList.remove("on"); void ui.prog.offsetWidth; ui.prog.classList.add("on");
  }
  function wireLeave() {
    window.addEventListener("beforeunload", leaving);
    // links that leave the app (browser, roblox://, downloads) must not dim the page
    document.addEventListener("click", function (e) {
      var a = e.target && e.target.closest ? e.target.closest("a[href]") : null;
      if (!a) return;
      if (!isInside(a.href) || a.hasAttribute("download")) skipUntil = Date.now() + 900;
    }, true);
    window.addEventListener("pageshow", function (e) {
      if (e.persisted && ui.fade) { ui.fade.classList.remove("leave"); ui.spin.classList.remove("on"); ui.fade.classList.add("out"); }
    });
  }

  // ---------- go ----------
  whenRoot(function () {
    var root = document.documentElement;
    root.classList.add("why148-app");
    root.appendChild(pageCss);
    // a viewport tag keeps every page responsive in the window
    var ready = function () {
      if (!document.querySelector('meta[name="viewport"]') && document.head) {
        var m = document.createElement("meta");
        m.name = "viewport"; m.content = "width=device-width,initial-scale=1";
        document.head.appendChild(m);
      }
    };
    build();
    if (canIpc) {
      wireWindow();
      ui.back.addEventListener("click", function () { history.back(); });
      ui.reload.addEventListener("click", hardReload);
      ui.upd.addEventListener("click", window.__WHY148_UPDATE);
      wireKeys();
      if (zoom !== 1) setZoom(zoom, true);
    } else if (ui.home) {
      ui.home.addEventListener("click", function () { location.href = SITE + "/logs"; });
    }
    wireLeave();
    if (!C.debug) lockDown();
    fadeIn();
    document.addEventListener("DOMContentLoaded", function () {
      ready();
      watchLayout();
    });
  });
})();
