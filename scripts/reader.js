(() => {
  'use strict';
  const TOKEN = '__VELA_TOKEN__';
  const HOST_ID = '__vela_reader_root';

  function send(type, data) {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(JSON.stringify(Object.assign({ source: 'page', token: TOKEN, type }, data || {})));
      }
    } catch (_) { /* nada */ }
  }

  const existing = document.getElementById(HOST_ID);
  if (existing) {
    existing.remove();
    try { document.documentElement.style.overflow = ''; } catch (_) {}
    send('reader_state', { open: false });
    return;
  }

  const JUNK = [
    'script', 'style', 'noscript', 'iframe', 'form', 'nav', 'aside', 'footer', 'header',
    'button', 'input', 'select', 'textarea', 'svg', 'canvas', 'video', 'audio', 'object',
    'embed', 'template', 'dialog', '[role="navigation"]', '[role="banner"]',
    '[role="contentinfo"]', '[aria-hidden="true"]', '.ad', '.ads', '.advertisement',
    '.newsletter', '.share', '.social', '.comments', '#comments', '.related', '.sidebar',
    '.promo', '.cookie-banner', '.cookie-consent', '.popup', '.modal', '.toolbar'
  ].join(',');

  function textLength(el) {
    try { return ((el.innerText || el.textContent || '').trim()).length; } catch (_) { return 0; }
  }

  function linkDensity(el) {
    try {
      const total = textLength(el);
      if (!total) return 1;
      let linkText = 0;
      for (const a of el.querySelectorAll('a')) linkText += textLength(a);
      return Math.min(1, linkText / total);
    } catch (_) { return 0; }
  }

  function pickCandidate() {
    const selectors = [
      'article', 'main', '[role="main"]', '.post-content', '.entry-content', '.article-content',
      '.article-body', '.post-body', '.story-body', '.content-body', '#article-body',
      '.markdown-body', '.rich-text', '.blog-post', '.single-post'
    ];
    let best = null;
    let bestScore = 0;
    const seen = new Set();
    for (const sel of selectors) {
      for (const el of document.querySelectorAll(sel)) {
        if (seen.has(el)) continue;
        seen.add(el);
        const len = textLength(el);
        if (len < 120) continue;
        const paragraphs = el.querySelectorAll('p').length;
        const score = len * (1 - linkDensity(el) * 0.85) + paragraphs * 45;
        if (score > bestScore) { bestScore = score; best = el; }
      }
    }
    if (best) return best;
    // Fallback: el contenedor con más párrafos.
    let fallback = document.body;
    let bestParagraphs = 0;
    for (const el of document.querySelectorAll('div, section, td')) {
      const ps = el.querySelectorAll(':scope > p, :scope > div > p').length;
      const len = textLength(el);
      if (ps > bestParagraphs && len > 500 && linkDensity(el) < 0.45) {
        bestParagraphs = ps;
        fallback = el;
      }
    }
    return fallback;
  }

  const ALLOWED = new Set([
    'P', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'BLOCKQUOTE', 'UL', 'OL', 'LI', 'PRE', 'CODE',
    'EM', 'STRONG', 'B', 'I', 'U', 'S', 'DEL', 'MARK', 'SUP', 'SUB', 'A', 'IMG', 'FIGURE',
    'FIGCAPTION', 'BR', 'HR', 'TABLE', 'THEAD', 'TBODY', 'TR', 'TD', 'TH', 'SPAN'
  ]);
  const UNWRAP = new Set(['DIV', 'SECTION', 'ARTICLE', 'MAIN', 'HEADER', 'FOOTER', 'CENTER', 'FONT', 'SMALL', 'LABEL']);
  const DROP = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'IFRAME', 'FORM', 'BUTTON', 'INPUT', 'SELECT', 'TEXTAREA', 'SVG', 'CANVAS', 'VIDEO', 'AUDIO', 'OBJECT', 'EMBED', 'TEMPLATE', 'NAV', 'ASIDE', 'DIALOG']);

  function cleanNode(node) {
    if (node.nodeType === Node.TEXT_NODE) {
      return document.createTextNode(node.nodeValue || '');
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return null;
    const tag = node.tagName;
    if (DROP.has(tag)) return null;

    if (UNWRAP.has(tag)) {
      const frag = document.createDocumentFragment();
      for (const child of node.childNodes) {
        const cleaned = cleanNode(child);
        if (cleaned) frag.appendChild(cleaned);
      }
      return frag;
    }
    if (!ALLOWED.has(tag)) {
      const frag = document.createDocumentFragment();
      for (const child of node.childNodes) {
        const cleaned = cleanNode(child);
        if (cleaned) frag.appendChild(cleaned);
      }
      return frag;
    }

    if (tag === 'IMG') {
      const src = node.currentSrc || node.getAttribute('src') || '';
      if (!/^(https?:|data:image\/)/i.test(src)) return null;
      const w = parseInt(node.getAttribute('width') || '0', 10);
      const h = parseInt(node.getAttribute('height') || '0', 10);
      if ((w > 0 && w <= 2) || (h > 0 && h <= 2)) return null;
      const img = document.createElement('img');
      img.src = src;
      img.alt = node.getAttribute('alt') || '';
      img.loading = 'lazy';
      img.decoding = 'async';
      return img;
    }

    if (tag === 'A') {
      const href = node.getAttribute('href') || '';
      const span = document.createElement('span');
      if (/^https?:\/\//i.test(href)) {
        const a = document.createElement('a');
        a.href = href;
        a.target = '_blank';
        a.rel = 'noopener noreferrer';
        for (const child of node.childNodes) {
          const cleaned = cleanNode(child);
          if (cleaned) a.appendChild(cleaned);
        }
        return a;
      }
      for (const child of node.childNodes) {
        const cleaned = cleanNode(child);
        if (cleaned) span.appendChild(cleaned);
      }
      return span;
    }

    if (tag === 'BR' || tag === 'HR') return document.createElement(tag.toLowerCase());

    const el = document.createElement(tag.toLowerCase());
    for (const child of node.childNodes) {
      const cleaned = cleanNode(child);
      if (cleaned) el.appendChild(cleaned);
    }
    if (tag === 'P' || tag === 'LI' || tag === 'H1' || tag === 'H2' || tag === 'H3' || tag === 'H4' || tag === 'BLOCKQUOTE') {
      if (!textLength(el) && !el.querySelector('img')) return null;
    }
    return el;
  }

  let candidate;
  try {
    candidate = pickCandidate();
  } catch (_) {
    candidate = document.body;
  }
  if (!candidate) {
    send('toast', { message: 'No se pudo leer esta página.', tone: 'warn' });
    send('reader_state', { open: false });
    return;
  }

  const title = (() => {
    try {
      const h1 = candidate.querySelector('h1') || document.querySelector('h1');
      const t = h1 && h1.innerText ? h1.innerText.trim() : '';
      if (t && t.length > 3) return t;
      return (document.title || '').split(/\s+[|\-–—]\s+/)[0].trim() || document.title || 'Sin título';
    } catch (_) { return document.title || 'Sin título'; }
  })();

  const site = (() => {
    try { return location.hostname.replace(/^www\./i, ''); } catch (_) { return ''; }
  })();

  const byline = (() => {
    try {
      const meta = document.querySelector('meta[name="author"]');
      if (meta && meta.content) return meta.content.trim();
      const rel = document.querySelector('[rel="author"]');
      if (rel && rel.innerText) return rel.innerText.trim();
    } catch (_) {}
    return '';
  })();

  const hero = (() => {
    try {
      const og = document.querySelector('meta[property="og:image"], meta[name="twitter:image"]');
      const src = og && (og.content || '').trim();
      if (src && /^https?:\/\//i.test(src)) return src;
    } catch (_) {}
    return '';
  })();

  let bodyLen = 0;
  let content;
  try {
    const clone = candidate.cloneNode(true);
    for (const el of clone.querySelectorAll(JUNK)) el.remove();
    // Evita duplicar el título y la firma que ya pinta la cabecera del lector.
    const wantedTitle = title.trim().toLowerCase();
    for (const h of Array.from(clone.querySelectorAll('h1'))) {
      const t = (h.textContent || '').trim().toLowerCase();
      if (!t || t === wantedTitle) h.remove();
    }
    for (const el of Array.from(clone.querySelectorAll('.byline, [class*="byline"], p:has([rel="author"]), .post-meta, .article-meta, .entry-meta'))) {
      el.remove();
    }
    content = document.createDocumentFragment();
    for (const child of clone.childNodes) {
      const cleaned = cleanNode(child);
      if (cleaned) content.appendChild(cleaned);
    }
    const probe = document.createElement('div');
    probe.appendChild(content.cloneNode(true));
    bodyLen = textLength(probe);
  } catch (_) {
    bodyLen = 0;
  }

  if (bodyLen < 420) {
    send('toast', { message: 'No se pudo extraer el artículo de esta página.', tone: 'warn' });
    send('reader_state', { open: false });
    return;
  }

  const dark = !window.matchMedia || window.matchMedia('(prefers-color-scheme: dark)').matches;
  const host = document.createElement('div');
  host.id = HOST_ID;
  host.style.cssText = 'position:fixed;inset:0;z-index:2147483647;display:block;';
  const shadow = host.attachShadow({ mode: 'open' });

  const css = `
    :host { all: initial; }
    * { box-sizing: border-box; }
    ::highlight(vela-find) { background-color: rgba(245, 180, 92, 0.34); color: inherit; }
    ::highlight(vela-find-current) { background-color: #f5b45c; color: #1b1305; }
    .root {
      --bg: #0b0d10; --ink: #f0eadf; --muted: #9a958a; --soft: #c9c2b5; --accent: #f5b45c;
      --line: rgba(255,255,255,.1); --card: rgba(255,255,255,.045); --code: #151a21;
      position: fixed; inset: 0; overflow-y: auto; background: var(--bg); color: var(--ink);
      font-family: Georgia, 'Iowan Old Style', 'Palatino Linotype', 'Book Antiqua', serif;
      -webkit-font-smoothing: antialiased; scroll-behavior: smooth;
    }
    .root.light {
      --bg: #f6f1e7; --ink: #1e1b16; --muted: #716b60; --soft: #4b463d; --accent: #c66a1e;
      --line: rgba(30,27,22,.12); --card: rgba(30,27,22,.045); --code: #ebe4d6;
    }
    .bar {
      position: sticky; top: 0; z-index: 5; display: flex; align-items: center; justify-content: space-between;
      gap: 16px; height: 58px; padding: 0 22px;
      background: color-mix(in srgb, var(--bg) 86%, transparent);
      backdrop-filter: blur(18px); -webkit-backdrop-filter: blur(18px);
      border-bottom: 1px solid var(--line);
      font-family: Inter, 'Segoe UI', system-ui, -apple-system, sans-serif;
    }
    .brand { display: flex; align-items: center; gap: 10px; font-size: 12.5px; font-weight: 600; letter-spacing: .02em; color: var(--soft); }
    .flame { width: 18px; height: 18px; border-radius: 50%; background: radial-gradient(circle at 50% 65%, var(--accent), transparent 72%); box-shadow: 0 0 16px color-mix(in srgb, var(--accent) 55%, transparent); }
    .brand small { color: var(--muted); font-weight: 500; letter-spacing: .08em; text-transform: uppercase; font-size: 10px; }
    .tools { display: flex; align-items: center; gap: 6px; }
    button {
      appearance: none; border: 1px solid var(--line); background: var(--card); color: var(--ink);
      font-family: inherit; font-size: 13px; font-weight: 600; border-radius: 999px;
      height: 34px; min-width: 34px; padding: 0 12px; cursor: pointer; transition: background .15s, border-color .15s, transform .15s;
    }
    button:hover { background: color-mix(in srgb, var(--ink) 10%, transparent); border-color: color-mix(in srgb, var(--ink) 22%, transparent); }
    button:active { transform: scale(.96); }
    button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
    button.icon { padding: 0; width: 34px; }
    .wrap { max-width: 740px; margin: 0 auto; padding: 46px 26px 110px; }
    .site {
      display: inline-flex; align-items: center; gap: 8px; font-family: Inter, 'Segoe UI', system-ui, sans-serif;
      font-size: 11.5px; font-weight: 600; letter-spacing: .1em; text-transform: uppercase; color: var(--accent);
      padding: 6px 11px; border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
      border-radius: 999px; background: color-mix(in srgb, var(--accent) 9%, transparent);
    }
    h1.title {
      font-family: 'Instrument Serif', Georgia, 'Times New Roman', serif; font-weight: 400;
      font-size: clamp(38px, 5.4vw, 62px); line-height: 1.04; letter-spacing: -0.015em;
      margin: 22px 0 18px; text-wrap: balance;
    }
    .meta { display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; color: var(--muted); font-family: Inter, 'Segoe UI', system-ui, sans-serif; font-size: 13px; padding-bottom: 26px; border-bottom: 1px solid var(--line); margin-bottom: 30px; }
    .meta b { color: var(--soft); font-weight: 600; }
    .hero { width: 100%; max-height: 440px; object-fit: cover; border-radius: 18px; margin: 0 0 32px; border: 1px solid var(--line); display: block; }
    .content { font-size: var(--reader-size, 19px); line-height: 1.72; color: var(--ink); overflow-wrap: break-word; }
    .content > *:first-child { margin-top: 0; }
    .content p { margin: 0 0 1.25em; }
    .content h1, .content h2, .content h3, .content h4 { font-family: Inter, 'Segoe UI', system-ui, sans-serif; line-height: 1.25; letter-spacing: -0.02em; color: var(--ink); margin: 1.9em 0 .65em; font-weight: 700; }
    .content h2 { font-size: 1.45em; } .content h3 { font-size: 1.2em; } .content h4 { font-size: 1.05em; }
    .content a { color: var(--accent); text-decoration: underline; text-decoration-thickness: 1px; text-underline-offset: 3px; }
    .content a:hover { text-decoration-thickness: 2px; }
    .content blockquote { margin: 1.6em 0; padding: 4px 0 4px 22px; border-left: 3px solid var(--accent); color: var(--soft); font-style: italic; font-size: 1.08em; }
    .content ul, .content ol { padding-left: 1.4em; margin: 0 0 1.3em; } .content li { margin: .45em 0; }
    .content img { max-width: 100%; height: auto; border-radius: 12px; margin: 1.4em auto; display: block; }
    .content figure { margin: 1.8em 0; } .content figcaption { text-align: center; color: var(--muted); font-family: Inter, sans-serif; font-size: .78em; margin-top: -0.8em; }
    .content pre { background: var(--code); border: 1px solid var(--line); border-radius: 12px; padding: 16px 18px; overflow-x: auto; font-family: 'JetBrains Mono', Consolas, monospace; font-size: .78em; line-height: 1.6; margin: 0 0 1.4em; }
    .content code { font-family: 'JetBrains Mono', Consolas, monospace; font-size: .86em; background: var(--code); border-radius: 5px; padding: 2px 5px; }
    .content pre code { background: none; padding: 0; font-size: 1em; }
    .content hr { border: 0; border-top: 1px solid var(--line); margin: 2.2em auto; width: 42%; }
    .content table { width: 100%; border-collapse: collapse; margin: 0 0 1.4em; font-family: Inter, sans-serif; font-size: .82em; }
    .content th, .content td { border: 1px solid var(--line); padding: 8px 10px; text-align: left; }
    .end { margin-top: 54px; padding-top: 26px; border-top: 1px solid var(--line); display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 14px; font-family: Inter, 'Segoe UI', system-ui, sans-serif; font-size: 13px; color: var(--muted); }
    .end button { height: 38px; padding: 0 18px; }
    @media (max-width: 640px) { .wrap { padding: 30px 20px 80px; } .bar { padding: 0 14px; } .brand small { display: none; } }
    @media (prefers-reduced-motion: reduce) { * { scroll-behavior: auto !important; transition: none !important; } }
  `;

  shadow.innerHTML = `
    <style>${css}</style>
    <div class="root ${dark ? '' : 'light'}" role="document" aria-label="Modo lectura">
      <div class="bar">
        <div class="brand"><span class="flame" aria-hidden="true"></span><span>Vela</span><small>Modo lectura</small></div>
        <div class="tools">
          <button class="icon" data-action="smaller" title="Reducir texto" aria-label="Reducir tamaño de texto">A−</button>
          <button class="icon" data-action="bigger" title="Aumentar texto" aria-label="Aumentar tamaño de texto">A+</button>
          <button data-action="close" title="Cerrar modo lectura (Esc)" aria-label="Cerrar modo lectura">Volver a la página</button>
        </div>
      </div>
      <div class="wrap">
        <div class="site">${site ? site.replace(/[<>&]/g, '') : 'Artículo'}</div>
        <h1 class="title"></h1>
        <div class="meta"></div>
        <div class="content" id="content"></div>
        <div class="end">
          <span>Fin del artículo · ${site ? site.replace(/[<>&]/g, '') : 'Vela'}</span>
          <button data-action="close">Volver a la página original</button>
        </div>
      </div>
    </div>
  `;

  const rootEl = shadow.querySelector('.root');
  shadow.querySelector('.title').textContent = title;
  const meta = shadow.querySelector('.meta');
  if (byline) {
    const b = document.createElement('span');
    b.innerHTML = 'Por <b></b>';
    b.querySelector('b').textContent = byline;
    meta.appendChild(b);
  }
  const siteSpan = document.createElement('span');
  siteSpan.textContent = site;
  meta.appendChild(siteSpan);
  const dateSpan = document.createElement('span');
  try {
    dateSpan.textContent = new Date().toLocaleDateString('es', { day: 'numeric', month: 'long', year: 'numeric' });
  } catch (_) {}
  meta.appendChild(dateSpan);

  if (hero) {
    const img = document.createElement('img');
    img.className = 'hero';
    img.src = hero;
    img.alt = '';
    img.referrerPolicy = 'no-referrer';
    img.addEventListener('error', () => img.remove(), { once: true });
    shadow.querySelector('.wrap').insertBefore(img, shadow.querySelector('.content'));
  }
  shadow.getElementById('content').appendChild(content);

  let size = 19;
  function close() {
    host.remove();
    try { document.documentElement.style.overflow = ''; } catch (_) {}
    try { if (typeof window.__velaFind === 'function') window.__velaFind('', false); } catch (_) {}
    send('reader_state', { open: false });
    document.removeEventListener('keydown', onKey, true);
  }
  function onKey(e) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }
  shadow.addEventListener('click', (e) => {
    const btn = e.target && e.target.closest ? e.target.closest('button[data-action]') : null;
    if (!btn) return;
    const action = btn.getAttribute('data-action');
    if (action === 'close') close();
    else if (action === 'bigger') { size = Math.min(26, size + 1); shadow.getElementById('content').style.setProperty('--reader-size', size + 'px'); shadow.getElementById('content').style.fontSize = size + 'px'; }
    else if (action === 'smaller') { size = Math.max(16, size - 1); shadow.getElementById('content').style.setProperty('--reader-size', size + 'px'); shadow.getElementById('content').style.fontSize = size + 'px'; }
  });
  document.addEventListener('keydown', onKey, true);
  try { document.documentElement.style.overflow = 'hidden'; } catch (_) {}
  document.documentElement.appendChild(host);
  rootEl.scrollTop = 0;
  send('reader_state', { open: true });
})();
