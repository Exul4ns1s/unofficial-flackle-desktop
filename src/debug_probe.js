// Only injected when FLACKLE_DEVTOOLS is set.
(function () {
  if (window.self !== window.top) return;
  addEventListener('error', e => console.log('PROBE error: ' + e.message + ' @ ' + e.filename + ':' + e.lineno));
  addEventListener('unhandledrejection', e => console.log('PROBE rejection: ' + (e.reason && (e.reason.stack || e.reason))));
  setTimeout(() => {
    const b = document.body;
    console.log('PROBE url=' + location.href + ' textLen=' + (b ? b.innerText.length : -1) +
      ' text=' + JSON.stringify(b ? b.innerText.slice(0, 300) : ''));
    const hidden = [...document.querySelectorAll('body *')].filter(el => {
      const cs = getComputedStyle(el); return el.children.length > 2 && (cs.opacity === '0' || cs.visibility === 'hidden');
    }).slice(0, 5).map(el => el.tagName + '.' + String(el.className).slice(0, 80) + ' op=' + getComputedStyle(el).opacity);
    console.log('PROBE hidden=' + JSON.stringify(hidden));
    console.log('PROBE rAF test start'); let n = 0; const t0 = performance.now();
    (function f() { if (++n < 30) requestAnimationFrame(f); else console.log('PROBE 30 rAF in ' + Math.round(performance.now() - t0) + 'ms'); })();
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
        console.log('PROBE fetch ' + u + ' -> ' + r.status + ' in ' + Math.round(performance.now() - t0) + 'ms body=' + JSON.stringify(body));
      } catch (e) {
        console.log('PROBE fetch ' + u + ' FAILED after ' + Math.round(performance.now() - t0) + 'ms: ' + e);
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
    console.log('PROBE controls(' + ins.length + ')=' + JSON.stringify(ins.slice(0, 12)));
    function walk(el, d) { if (d > 7) return ''; const cs = getComputedStyle(el); const r = el.getBoundingClientRect();
      let s = '  '.repeat(d) + el.tagName.toLowerCase() + '.' + String(el.className).slice(0, 60) + ' [' + cs.display + ' op' + cs.opacity + ' ' + Math.round(r.width) + 'x' + Math.round(r.height) + ']\n';
      for (const c of el.children) if (!['SCRIPT', 'STYLE', 'LINK', 'svg', 'path'].includes(c.tagName)) s += walk(c, d + 1); return s; }
    console.log('PROBE TREE\n' + walk(document.body, 0).slice(0, 6000));
    console.log('PROBE viewport=' + innerWidth + 'x' + innerHeight + ' ua=' + navigator.userAgent);
  }, 9000);
})();
