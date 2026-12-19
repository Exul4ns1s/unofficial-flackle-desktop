// Saved before the site runs, in case it replaces console methods later.
const __flackleLog = console.error.bind(console);
// Only injected when FLACKLE_DEVTOOLS is set.
(function () {
  if (window.self !== window.top) return;
  addEventListener('error', e => __flackleLog('PROBE error: ' + e.message + ' @ ' + e.filename + ':' + e.lineno));
  addEventListener('unhandledrejection', e => __flackleLog('PROBE rejection: ' + (e.reason && (e.reason.stack || e.reason))));
  setTimeout(() => {
    const b = document.body;
    __flackleLog('PROBE url=' + location.href + ' textLen=' + (b ? b.innerText.length : -1) +
      ' text=' + JSON.stringify(b ? b.innerText.slice(0, 300) : ''));
    const hidden = [...document.querySelectorAll('body *')].filter(el => {
      const cs = getComputedStyle(el); return el.children.length > 2 && (cs.opacity === '0' || cs.visibility === 'hidden');
    }).slice(0, 5).map(el => el.tagName + '.' + String(el.className).slice(0, 80) + ' op=' + getComputedStyle(el).opacity);
    __flackleLog('PROBE hidden=' + JSON.stringify(hidden));
    __flackleLog('PROBE rAF test start'); let n = 0; const t0 = performance.now();
    (function f() { if (++n < 30) requestAnimationFrame(f); else __flackleLog('PROBE 30 rAF in ' + Math.round(performance.now() - t0) + 'ms'); })();
  }, 8000);
})();
(function () {
  if (window.self !== window.top) return;
  setTimeout(async () => {
    for (const [u, opt] of [['/api/auth/me', {}], ['/api/auth/refresh', { method: 'POST' }]]) {
      const t0 = performance.now();
      const ctl = new AbortController(); const to = setTimeout(() => ctl.abort(), 10000);
      try {
        const r = await fetch(u, { ...opt, credentials: 'include', headers: { 'X-Requested-With': 'XMLHttpRequest' }, signal: ctl.signal });
        const body = (await r.text()).slice(0, 200);
        __flackleLog('PROBE fetch ' + u + ' -> ' + r.status + ' in ' + Math.round(performance.now() - t0) + 'ms body=' + JSON.stringify(body));
      } catch (e) {
        __flackleLog('PROBE fetch ' + u + ' FAILED after ' + Math.round(performance.now() - t0) + 'ms: ' + e);
      } finally { clearTimeout(to); }
    }
  }, 3000);
})();
(function () {
  if (window.self !== window.top) return;
  setTimeout(() => {
    const ins = [...document.querySelectorAll('input,button,form')].map(el => {
      const cs = getComputedStyle(el); const r = el.getBoundingClientRect();
      return el.tagName + '[' + (el.type || '') + ',' + (el.name || el.id || '') + '] disp=' + cs.display + ' vis=' + cs.visibility + ' op=' + cs.opacity + ' rect=' + [r.x, r.y, r.width, r.height].map(Math.round);
    });
    __flackleLog('PROBE controls(' + ins.length + ')=' + JSON.stringify(ins.slice(0, 12)));
    function walk(el, d) { if (d > 7) return ''; const cs = getComputedStyle(el); const r = el.getBoundingClientRect();
      let s = '  '.repeat(d) + el.tagName.toLowerCase() + '.' + String(el.className).slice(0, 60) + ' [' + cs.display + ' op' + cs.opacity + ' ' + Math.round(r.width) + 'x' + Math.round(r.height) + ']\n';
      for (const c of el.children) if (!['SCRIPT', 'STYLE', 'LINK', 'svg', 'path'].includes(c.tagName)) s += walk(c, d + 1); return s; }
    __flackleLog('PROBE TREE\n' + walk(document.body, 0).slice(0, 6000));
    __flackleLog('PROBE viewport=' + innerWidth + 'x' + innerHeight + ' ua=' + navigator.userAgent);
  }, 9000);
})();
(function () {
  if (window.self !== window.top) return;
  setTimeout(() => {
    __flackleLog('PROBE e2ee RTCPeerConnection=' + typeof RTCPeerConnection +
      ' RTCRtpScriptTransform=' + typeof RTCRtpScriptTransform +
      ' createEncodedStreams=' + (typeof RTCRtpSender !== 'undefined' && typeof RTCRtpSender.prototype.createEncodedStreams) +
      ' getUserMedia=' + typeof navigator.mediaDevices?.getUserMedia +
      ' getDisplayMedia=' + typeof navigator.mediaDevices?.getDisplayMedia +
      ' tauri=' + ('__TAURI_INTERNALS__' in window) + ' controls=' + !!document.getElementById('flackle-linux-controls') + ' url=' + location.href);
  }, 4000);
})();
(function () {
  if (window.self !== window.top) return;
  // Console-independent signal: shows up as the window title "(7) Flackle".
  setTimeout(() => window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke('set_unread_badge', { count: 7 }), 5000);
})();
(function () {
  if (window.self !== window.top) return;
  const r = 'rtc=' + typeof RTCPeerConnection + ',st=' + typeof RTCRtpScriptTransform +
    ',es=' + (typeof RTCRtpSender !== 'undefined' && typeof RTCRtpSender.prototype.createEncodedStreams) +
    ',ctl=' + !!document.getElementById('flackle-linux-controls');
  setInterval(() => { document.title = 'PROBE ' + r + ',ctl2=' + !!document.getElementById('flackle-linux-controls'); }, 1000);
})();
