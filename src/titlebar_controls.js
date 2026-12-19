// Minimize / maximize / close buttons in the top-right of Flackle's 32px desktop title bar.
// The Windows client draws these in a separate overlay webview; here they're injected
// into the page inside a closed shadow root so the site's CSS can't touch them.
(function () {
  if (window.self !== window.top) return;
  if (!/(^|\.)flackle\.com$/.test(location.hostname)) return;

  function invoke(cmd, args) {
    return window.__TAURI_INTERNALS__.invoke(cmd, args || {});
  }

  function mount() {
    if (document.getElementById('flackle-linux-controls')) return;
    const host = document.createElement('div');
    host.id = 'flackle-linux-controls';
    host.style.cssText =
      'position:fixed;top:0;right:0;width:100px;height:32px;z-index:2147483647;';
    const root = host.attachShadow({ mode: 'closed' });
    root.innerHTML = `
      <style>
        .c { display:flex; width:100px; height:32px; }
        button { flex:1; height:32px; background:transparent; border:none; outline:none;
                 color:rgba(255,255,255,.75); cursor:default; display:flex;
                 align-items:center; justify-content:center; padding:0; }
        button:hover { background:rgba(255,255,255,.08); color:#fff; }
        #x:hover { background:#e81123; color:#fff; }
      </style>
      <div class="c">
        <button id="min" title="Minimize"><svg width="16" height="16" viewBox="0 0 24 24"><path fill="currentColor" d="M19 13H5v-2h14z"/></svg></button>
        <button id="max" title="Maximize"><svg width="14" height="14" viewBox="0 0 24 24"><path fill="currentColor" d="M4 4h16v16H4zm2 4v10h12V8z"/></svg></button>
        <button id="x" title="Close"><svg width="16" height="16" viewBox="0 0 24 24"><path fill="currentColor" d="M13.46 12L19 17.54V19h-1.46L12 13.46L6.46 19H5v-1.46L10.54 12L5 6.46V5h1.46L12 10.54L17.54 5H19v1.46z"/></svg></button>
      </div>`;
    root.getElementById('min').onclick = () =>
      invoke('plugin:window|minimize', { label: 'main' }).catch(() => {});
    root.getElementById('max').onclick = () =>
      invoke('plugin:window|toggle_maximize', { label: 'main' }).catch(() => {});
    root.getElementById('x').onclick = () =>
      invoke('request_window_close').catch(() =>
        invoke('plugin:window|hide', { label: 'main' }).catch(() => {})
      );
    (document.body || document.documentElement).appendChild(host);
  }

  function start() {
    mount();
    // React hydration can drop unknown <body> children; re-mount if removed.
    new MutationObserver(() => {
      if (!document.getElementById('flackle-linux-controls')) mount();
    }).observe(document.body, { childList: true });
  }

  // Chromium runs injected scripts at document start, possibly before <body> exists.
  function whenBodyReady() {
    if (document.body) {
      start();
    } else {
      document.addEventListener('DOMContentLoaded', whenBodyReady, { once: true });
    }
  }
  try {
    whenBodyReady();
  } catch (e) {
    console.error('[flackle-linux] title bar controls failed:', e);
  }
})();
