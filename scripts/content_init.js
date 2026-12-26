(() => {
  'use strict';
  const TOKEN = '__VELA_TOKEN__';
  const IS_TOP = (() => {
    try { return window.top === window; } catch (_) { return false; }
  })();

  const rawPost = (window.ipc && typeof window.ipc.postMessage === 'function')
    ? window.ipc.postMessage.bind(window.ipc)
    : null;

  function send(type, data) {
    if (!rawPost) return;
    try {
      rawPost(JSON.stringify(Object.assign({ source: 'page', token: TOKEN, type }, data || {})));
    } catch (_) { /* nada */ }
  }

  // -----------------------------------------------------------------------
  // Atajos de teclado del navegador (funcionan aunque el foco esté en la página)
  // -----------------------------------------------------------------------
  function isEditable(el) {
    if (!el) return false;
    const tag = (el.tagName || '').toLowerCase();
    return tag === 'input' || tag === 'textarea' || tag === 'select' || el.isContentEditable === true;
  }

  window.addEventListener('keydown', (e) => {
    if (e.isComposing) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const key = (e.key || '').toLowerCase();
    const code = e.code || '';
    const letter = (l) => key === l || code === 'Key' + l.toUpperCase();
    let action = null;

    // Esc sale de la pantalla completa del vídeo/página (pantalla completa real).
    if (!ctrl && !e.altKey && key === 'escape' && document.fullscreenElement) {
      e.preventDefault();
      e.stopPropagation();
      try { document.exitFullscreen().catch(function () {}); } catch (_) { /* nada */ }
      return;
    }

    if (ctrl && !e.altKey && !e.shiftKey) {
      if (letter('t')) action = 'new_tab';
      else if (letter('w')) action = 'close_tab';
      else if (letter('l')) action = 'focus_url';
      else if (letter('k')) action = 'commands';
      else if (letter('f')) action = 'find';
      else if (letter('h')) action = 'history';
      else if (letter('j')) action = 'downloads';
      else if (letter('d')) action = 'toggle_bookmark';
      else if (letter('b')) action = 'bookmarks';
      else if (letter('r')) action = 'reload';
      else if (letter('p')) action = 'print';
      else if (key === ',' || code === 'Comma') action = 'settings';
      else if (key === '+' || key === '=' || code === 'NumpadAdd') action = 'zoom_in';
      else if (key === '-' || key === '_' || code === 'NumpadSubtract') action = 'zoom_out';
      else if (key === '0' || code === 'Numpad0') action = 'zoom_reset';
      else if (key === 'tab') action = 'next_tab';
      else if (/^[1-9]$/.test(key) || /^Digit[1-9]$/.test(code)) {
        const n = /^[1-9]$/.test(key) ? key : code.slice(5);
        action = 'tab_' + n;
      }
    } else if (ctrl && e.shiftKey && !e.altKey) {
      if (letter('t')) action = 'reopen_tab';
      else if (letter('n')) action = 'private_window';
      else if (letter('p') || letter('k')) action = 'commands';
      else if (key === 'tab') action = 'prev_tab';
      else if (key === 'delete' || key === 'backspace') action = 'clear_data';
      else if (letter('r')) action = 'reload';
    } else if (e.altKey && !ctrl && !e.shiftKey) {
      if (key === 'arrowleft') action = 'back';
      else if (key === 'arrowright') action = 'forward';
    } else if (!ctrl && !e.altKey) {
      if (key === 'f5') action = 'reload';
      else if (key === 'f6') action = 'focus_url';
      else if (key === 'f3') action = 'find_next';
      else if (key === 'f11') action = 'toggle_fullscreen';
      else if (key === 'browserback') action = 'back';
      else if (key === 'browserforward') action = 'forward';
    }

    if (action) {
      e.preventDefault();
      e.stopPropagation();
      if (typeof e.stopImmediatePropagation === 'function') e.stopImmediatePropagation();
      send('shortcut', { action });
    }
  }, true);

  // Soltar Ctrl o Alt confirma la pestaña resaltada en el selector (Ctrl+Tab / Alt+Tab).
  window.addEventListener('keyup', (e) => {
    if (e.key === 'Control' || e.key === 'Meta' || e.key === 'Alt') {
      send('shortcut', { action: 'switcher_end' });
    }
  }, true);

  // -----------------------------------------------------------------------
  // Enlaces: Ctrl+clic / clic central / Shift+clic -> nueva pestaña de Vela
  // -----------------------------------------------------------------------
  function anchorFromEvent(e) {
    if (!e.target || typeof e.target.closest !== 'function') return null;
    return e.target.closest('a[href]');
  }

  document.addEventListener('click', (e) => {
    if (e.defaultPrevented || e.button !== 0) return;
    if (!(e.ctrlKey || e.metaKey || e.shiftKey)) return;
    const a = anchorFromEvent(e);
    if (!a) return;
    if (a.hasAttribute('download')) return;
    const href = a.href;
    if (!/^https?:\/\//i.test(href)) return;
    if (a.target && a.target.toLowerCase() === '_blank' && !(e.ctrlKey || e.metaKey || e.shiftKey)) return;
    e.preventDefault();
    e.stopPropagation();
    if (typeof e.stopImmediatePropagation === 'function') e.stopImmediatePropagation();
    send('open_tab', { url: href, background: !e.shiftKey });
  }, true);

  document.addEventListener('auxclick', (e) => {
    if (e.button !== 1) return;
    const a = anchorFromEvent(e);
    if (!a || a.hasAttribute('download')) return;
    const href = a.href;
    if (!/^https?:\/\//i.test(href)) return;
    e.preventDefault();
    e.stopPropagation();
    if (typeof e.stopImmediatePropagation === 'function') e.stopImmediatePropagation();
    send('open_tab', { url: href, background: true });
  }, true);

  // -----------------------------------------------------------------------
  // Limpieza de URL visible + seguimiento de navegaciones SPA
  // -----------------------------------------------------------------------
  const TRACKING = new Set([
    'fbclid', 'gclid', 'gbraid', 'wbraid', 'dclid', 'msclkid', 'twclid', 'ttclid',
    'li_fat_id', 'igshid', 'mc_cid', 'mc_eid', 'yclid', '_hsenc', '_hsmi', 'mkt_tok',
    'vero_id', 'oly_anon_id', 'oly_enc_id', 'rb_clickid', 's_cid', 'wickedid', 'epik',
    'irclickid', 'scid', 'trk', 'trkCampaign', 'spm', 'scm'
  ]);

  function cleanUrl(raw) {
    try {
      const u = new URL(raw);
      if (u.protocol !== 'http:' && u.protocol !== 'https:') return raw;
      let changed = false;
      const keep = [];
      for (const [k, v] of u.searchParams.entries()) {
        const lk = k.toLowerCase();
        if (lk.startsWith('utm_') || TRACKING.has(k) || TRACKING.has(lk)) { changed = true; }
        else keep.push([k, v]);
      }
      if (!changed) return raw;
      const q = new URLSearchParams();
      for (const [k, v] of keep) q.append(k, v);
      const qs = q.toString();
      u.search = qs ? '?' + qs : '';
      return u.href;
    } catch (_) { return raw; }
  }

  function cleanVisibleUrl() {
    if (!IS_TOP) return;
    try {
      const cleaned = cleanUrl(location.href);
      if (cleaned !== location.href) {
        nativeReplaceState(history.state, '', cleaned);
      }
    } catch (_) { /* nada */ }
  }

  // -----------------------------------------------------------------------
  // Favicon, título y disponibilidad del modo lectura
  // -----------------------------------------------------------------------
  let lastMetaKey = '';
  let metaTimer = 0;

  function findFavicon() {
    try {
      const links = Array.from(document.querySelectorAll(
        'link[rel~="icon" i], link[rel="shortcut icon" i], link[rel="apple-touch-icon" i], link[rel="apple-touch-icon-precomposed" i]'
      ));
      let best = '';
      let bestScore = -1;
      for (const l of links) {
        const href = l.href;
        if (!href || !/^(https?:|data:image\/)/i.test(href)) continue;
        const rel = (l.getAttribute('rel') || '').toLowerCase();
        let score = rel.includes('apple-touch') ? 1 : 2;
        const sizes = l.getAttribute('sizes') || '';
        const m = sizes.match(/(\d+)/);
        if (m) score += Math.min(parseInt(m[1], 10), 512) / 100;
        if (score > bestScore) { bestScore = score; best = href; }
      }
      if (best) return best;
      if (location.origin && location.origin !== 'null') return new URL('/favicon.ico', location.origin).href;
    } catch (_) { /* nada */ }
    return '';
  }

  function estimateReader() {
    try {
      const article = document.querySelector('article, main, [role="main"], .post-content, .entry-content, .article-content');
      const text = (article ? (article.innerText || '') : (document.body ? document.body.innerText || '' : '')).trim();
      const paragraphs = document.querySelectorAll('article p, main p, [role="main"] p, .post-content p, .entry-content p').length;
      return text.length > 700 || (article && text.length > 350) || paragraphs >= 4;
    } catch (_) { return false; }
  }

  function reportMeta() {
    if (!IS_TOP) return;
    cleanVisibleUrl();
    const favicon = findFavicon();
    const canReader = estimateReader();
    const title = document.title || '';
    const url = location.href;
    const key = url + '|' + favicon + '|' + canReader + '|' + title;
    if (key === lastMetaKey) return;
    lastMetaKey = key;
    send('meta', { favicon, canReader, title, url });
  }

  function scheduleMeta(delay) {
    if (!IS_TOP) return;
    clearTimeout(metaTimer);
    metaTimer = setTimeout(reportMeta, typeof delay === 'number' ? delay : 250);
  }

  const nativePushState = History.prototype.pushState;
  const nativeReplaceState = History.prototype.replaceState;

  if (IS_TOP) {
    try {
      History.prototype.pushState = function () {
        const result = nativePushState.apply(this, arguments);
        setTimeout(() => { cleanVisibleUrl(); reportLocation(); scheduleMeta(220); }, 0);
        return result;
      };
      History.prototype.replaceState = function () {
        const result = nativeReplaceState.apply(this, arguments);
        setTimeout(() => { cleanVisibleUrl(); reportLocation(); scheduleMeta(220); }, 0);
        return result;
      };
    } catch (_) { /* nada */ }

    window.addEventListener('popstate', () => {
      setTimeout(() => { cleanVisibleUrl(); reportLocation(); scheduleMeta(200); }, 0);
    });
    window.addEventListener('hashchange', () => {
      setTimeout(() => { cleanVisibleUrl(); reportLocation(); }, 0);
    });

    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', () => scheduleMeta(60), { once: true });
    } else {
      scheduleMeta(30);
    }
    window.addEventListener('load', () => scheduleMeta(400), { once: true });
  }

  function reportLocation() {
    if (!IS_TOP) return;
    send('navigate', { url: location.href, title: document.title || '' });
  }

  // -----------------------------------------------------------------------
  // Estilo cosmético del escudo (oculta huecos publicitarios comunes)
  // -----------------------------------------------------------------------
  const COSMETIC_CSS = `
    iframe[src*="doubleclick.net"], iframe[src*="googlesyndication.com"],
    iframe[src*="googleadservices.com"], iframe[id^="google_ads_iframe"],
    iframe[name^="google_ads_iframe"], ins.adsbygoogle, .adsbygoogle,
    [id^="google_ads_iframe"], [id^="div-gpt-ad"], [data-ad-slot], [data-ad-client],
    #taboola-below-article-thumbnails, .trc_rbox_container, [id^="taboola-"],
    .OUTBRAIN, [class*="outbrain-widget"], [data-widget-id^="AR_"],
    .ad-banner, .advertisement, .ad-container, .ads-container, .sponsored-ad,
    [aria-label="Advertisement" i], [aria-label="Publicidad" i],
    [class*="ad-slot"], [id*="ad-slot"] { display: none !important; }
  `;
  let cosmeticStyle = null;
  let cosmeticWanted = true;
  function setCosmetic(on) {
    try {
      cosmeticWanted = !!on;
      if (on) {
        if (!cosmeticStyle) {
          cosmeticStyle = document.getElementById('__vela_cosmetic');
          if (!cosmeticStyle) {
            const parent = document.head || document.documentElement;
            if (!parent) return;
            cosmeticStyle = document.createElement('style');
            cosmeticStyle.id = '__vela_cosmetic';
            cosmeticStyle.textContent = COSMETIC_CSS;
            parent.appendChild(cosmeticStyle);
          }
        }
        cosmeticStyle.disabled = false;
      } else if (cosmeticStyle) {
        cosmeticStyle.disabled = true;
      }
    } catch (_) { /* nada */ }
  }
  // Activo por defecto; Rust lo desactiva solo si el escudo está apagado en el sitio.
  setCosmetic(true);
  document.addEventListener('DOMContentLoaded', () => {
    if (cosmeticWanted) setCosmetic(true);
  }, { once: true });
  try {
    Object.defineProperty(window, '__velaSetCosmetic', {
      value: setCosmetic, writable: false, configurable: false, enumerable: false
    });
  } catch (_) { /* nada */ }

  // -----------------------------------------------------------------------
  // Buscar en la página (CSS Custom Highlight API; sin mutar el DOM)
  // -----------------------------------------------------------------------
  const FIND_CSS = `
    ::highlight(vela-find) { background-color: rgba(245, 180, 92, 0.34); color: inherit; }
    ::highlight(vela-find-current) { background-color: #f5b45c; color: #1b1305; }
    @media (prefers-color-scheme: light) {
      ::highlight(vela-find) { background-color: rgba(198, 106, 30, 0.24); color: inherit; }
      ::highlight(vela-find-current) { background-color: #c66a1e; color: #fff8ee; }
    }
  `;
  try {
    const st = document.createElement('style');
    st.id = '__vela_find_style';
    st.textContent = FIND_CSS;
    (document.head || document.documentElement).appendChild(st);
  } catch (_) { /* nada */ }

  const findState = { query: '', ranges: [], index: -1, root: null };

  function clearHighlights() {
    try {
      if (window.CSS && CSS.highlights) {
        CSS.highlights.delete('vela-find');
        CSS.highlights.delete('vela-find-current');
      }
    } catch (_) { /* nada */ }
    findState.query = '';
    findState.ranges = [];
    findState.index = -1;
    findState.root = null;
  }

  function doFind(query, backwards) {
    const q = String(query == null ? '' : query);
    if (!q) {
      clearHighlights();
      send('find_result', { count: 0, index: 0 });
      return;
    }
    const readerRoot = document.getElementById('__vela_reader_root');
    const root = readerRoot && readerRoot.shadowRoot ? readerRoot.shadowRoot : document.body;
    const canHighlight = !!(window.CSS && CSS.highlights && typeof Highlight === 'function');

    if (!canHighlight) {
      try {
        const found = window.find(q, false, !!backwards, true, false, false, false);
        send('find_result', { count: found ? 1 : 0, index: found ? 1 : 0, approximate: true });
      } catch (_) {
        send('find_result', { count: 0, index: 0 });
      }
      return;
    }

    const qLower = q.toLocaleLowerCase();
    const same = findState.query === q && findState.root === root;
    if (!same) {
      findState.query = q;
      findState.root = root;
      findState.ranges = [];
      findState.index = -1;

      const skipTags = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEXTAREA', 'OPTION', 'SELECT', 'TITLE', 'SVG', 'CANVAS']);
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
        acceptNode(node) {
          if (!node.nodeValue || !node.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
          const parent = node.parentElement;
          if (parent && skipTags.has(parent.tagName)) return NodeFilter.FILTER_REJECT;
          return NodeFilter.FILTER_ACCEPT;
        }
      });
      const MAX = 600;
      let node;
      while ((node = walker.nextNode()) && findState.ranges.length < MAX) {
        const text = node.nodeValue;
        const lower = text.toLocaleLowerCase();
        if (lower.length !== text.length) {
          // Diferencias de longitud por mayúsculas especiales: búsqueda simple.
          let from = 0;
          let idx;
          while ((idx = text.toLocaleLowerCase().indexOf(qLower, from)) !== -1 && findState.ranges.length < MAX) {
            const range = document.createRange();
            range.setStart(node, idx);
            range.setEnd(node, Math.min(idx + q.length, text.length));
            findState.ranges.push(range);
            from = idx + Math.max(q.length, 1);
          }
          continue;
        }
        let from = 0;
        let idx;
        while ((idx = lower.indexOf(qLower, from)) !== -1 && findState.ranges.length < MAX) {
          const range = document.createRange();
          range.setStart(node, idx);
          range.setEnd(node, idx + q.length);
          findState.ranges.push(range);
          from = idx + Math.max(q.length, 1);
        }
      }
    }

    const ranges = findState.ranges;
    if (!ranges.length) {
      try { CSS.highlights.delete('vela-find'); CSS.highlights.delete('vela-find-current'); } catch (_) {}
      findState.index = -1;
      send('find_result', { count: 0, index: 0 });
      return;
    }

    if (findState.index === -1 || !same) {
      findState.index = backwards ? ranges.length - 1 : 0;
    } else {
      findState.index = (findState.index + (backwards ? -1 : 1) + ranges.length) % ranges.length;
    }

    try {
      const all = new Highlight();
      for (const r of ranges) all.add(r);
      const current = new Highlight(ranges[findState.index]);
      CSS.highlights.set('vela-find', all);
      CSS.highlights.set('vela-find-current', current);
      const range = ranges[findState.index];
      const rect = range.getBoundingClientRect();
      if (rect.top < 0 || rect.bottom > window.innerHeight) {
        const parent = range.startContainer.parentElement;
        if (parent && typeof parent.scrollIntoView === 'function') {
          parent.scrollIntoView({ block: 'center', behavior: 'instant' });
        }
      }
    } catch (_) { /* nada */ }

    send('find_result', { count: ranges.length, index: findState.index + 1 });
  }

  try {
    Object.defineProperty(window, '__velaFind', {
      value: function (query, backwards) { try { doFind(query, backwards); } catch (_) { send('find_result', { count: 0, index: 0 }); } },
      writable: false, configurable: false, enumerable: false
    });
  } catch (_) { /* nada */ }

  // Si la página se restaura desde bfcache, vuelve a reportar su estado.
  window.addEventListener('pageshow', (e) => {
    if (e.persisted) scheduleMeta(100);
  });
})();
