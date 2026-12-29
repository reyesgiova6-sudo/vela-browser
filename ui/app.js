/* ==========================================================================
   Vela — interfaz (chrome de la app)
   Habla con Rust por window.ipc.postMessage y recibe estado por window.__vela.
   ========================================================================== */
(() => {
  'use strict';

  // El mismo index.html/app.js se usa en la interfaz principal y en el WebView
  // ligero de paneles flotantes (index.html?panel=1).
  const PANEL_MODE = /[?&]panel=1(?:&|$)/.test(location.search || '');

  const REPO_URL = 'https://github.com/reyesgiova6-sudo/vela-browser';
  const MAX_HISTORY_ROWS = 300;
  const ENGINES_FALLBACK = [
    { id: 'ddg', name: 'DuckDuckGo', home_url: 'https://duckduckgo.com/' },
    { id: 'brave', name: 'Brave Search', home_url: 'https://search.brave.com/' },
    { id: 'startpage', name: 'Startpage', home_url: 'https://www.startpage.com/' },
    { id: 'google', name: 'Google', home_url: 'https://www.google.com/' },
    { id: 'bing', name: 'Bing', home_url: 'https://www.bing.com/' },
    { id: 'youtube', name: 'YouTube', home_url: 'https://www.youtube.com/' },
    { id: 'wikipedia', name: 'Wikipedia (es)', home_url: 'https://es.wikipedia.org/' },
    { id: 'github', name: 'GitHub', home_url: 'https://github.com/' }
  ];
  const BANGS = {
    g: 'google', google: 'google', ddg: 'ddg', d: 'ddg', duck: 'ddg', b: 'brave', brave: 'brave',
    sp: 'startpage', startpage: 'startpage', w: 'wikipedia', wiki: 'wikipedia', wikipedia: 'wikipedia',
    yt: 'youtube', youtube: 'youtube', gh: 'github', github: 'github', bing: 'bing'
  };

  // Tamaño lógico de la tarjeta flotante de cada panel sobre una página.
  const PANEL_SIZES = {
    menu: [410, 660], commands: [700, 560], shield: [720, 760], shortcuts: [760, 700],
    about: [640, 640], import: [800, 740], profiles: [860, 760], settings: [880, 820],
    history: [800, 740], bookmarks: [800, 740], downloads: [800, 740], default: [800, 740]
  };

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  const ipc = (msg) => {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(JSON.stringify(msg));
      }
    } catch (err) {
      console.warn('[vela] ipc', err);
    }
  };

  // ---------------------------------------------------------------------------
  // Estado
  // ---------------------------------------------------------------------------
  const PROFILE_COLORS = ['amber', 'mint', 'sky', 'rose', 'violet', 'lime', 'ocean', 'slate'];
  const PROFILE_EMOJIS = ['✦', '🚀', '🌙', '🌿', '🎧', '📚', '💼', '🎮', '✈️', '☕', '🔭', '🎨'];
  const BROWSER_LETTER = { chrome: 'G', edge: 'E', brave: 'B', chromium: 'C', vivaldi: 'V', opera: 'O', firefox: 'F', html: 'H' };

  const state = {
    tabs: [],
    activeTabId: 0,
    settings: {
      theme: 'dark', accent: 'amber', search_engine: 'ddg', shield_enabled: true,
      strict_tracking: true, restore_session: true, send_dnt: true, https_only: true,
      show_top_sites: true, show_newtab_stats: true, newtab_style: 'editorial',
      show_bookmarks_bar: true,
      newtab_bg: 'default', newtab_bg_animated: true, newtab_bg_dim: 25,
      new_tab_after_current: false, alt_tab_tabs: false, animations: true,
      suggest_tabs: true, suggest_bookmarks: true, suggest_history: true, suggest_sites: true,
      download_dir: '', auto_check_updates: true, shield_exceptions: []
    },
    update: { status: 'idle', currentVersion: '0.2.0', latestVersion: '', notes: '', publishedAt: '', htmlUrl: '', assetName: '', assetSize: 0, error: '', mode: 'exe', canSelfUpdate: true },
    profiles: [],
    activeProfileId: 'default',
    canManageProfiles: true,
    downloadDirEffective: '',
    bookmarks: [],
    downloads: [],
    topSites: [],
    stats: { blockedTotal: 0, blockedToday: 0, daily: {} },
    shield: { enabled: true, strict: true, blocklistSize: 0, siteHost: '', siteException: false, blockedOnPage: 0, domains: [] },
    private: false,
    version: '0.1.0',
    full: true,
    overlayOpen: false,
    findOpen: false,
    switcherOpen: false,
    switcherTick: 0,
    hasCustomBg: false,
    newtabBgRev: 1,
    canReopen: false,
    history: [],
    searchEngines: [],
    historyRev: 0
  };

  const DEFAULT_SETTINGS = JSON.parse(JSON.stringify(state.settings));
  const DEFAULT_UPDATE = JSON.parse(JSON.stringify(state.update));

  const ui = {
    overlay: null,
    overlayHoldUntil: 0,
    omniQuery: '',
    omniItems: [],
    omniIndex: 0,
    ntItems: [],
    ntIndex: 0,
    cmdQuery: '',
    cmdItems: [],
    cmdIndex: 0,
    histQuery: '',
    bmQuery: '',
    settingsSection: null,
    editingProfile: null,
    editEmoji: '✦',
    editColor: 'amber',
    newEmoji: '🚀',
    newColor: 'sky',
    importSources: null,
    importDone: {},
    openCreateProfile: false,
    findQuery: '',
    findCount: 0,
    findIndex: 0,
    findApprox: false,
    findTimer: 0,
    ntQuery: '',
    switcherTimer: 0,
    bgKey: '',
    lastPanelReq: null,
    confirm: null,
    dragTabId: null,
    dropTargetId: null,
    dropBefore: true,
    lastActiveId: 0,
    ready: false
  };

  const els = {
    app: $('#app'), stage: $('#stage'), newtab: $('#newtab'), overlay: $('#overlay'),
    newtabBg: $('#newtabBg'), switcher: $('#switcher'),
    omniPanel: $('#omniPanel'), panel: $('#panel'), tabs: $('#tabs'), newTabBtn: $('#newTabBtn'),
    privatePill: $('#privatePill'), loadingBar: $('#loadingBar'),
    backBtn: $('#backBtn'), forwardBtn: $('#forwardBtn'), reloadBtn: $('#reloadBtn'), reloadIcon: $('#reloadIcon'),
    siteIcon: $('#siteIcon'), siteIconUse: $('#siteIconUse'), urlInput: $('#urlInput'),
    readerBtn: $('#readerBtn'), bookmarkBtn: $('#bookmarkBtn'), shieldBtn: $('#shieldBtn'),
    shieldIconUse: $('#shieldIconUse'), shieldCount: $('#shieldCount'),
    downloadsBtn: $('#downloadsBtn'), dlDot: $('#dlDot'), bookmarksBtn: $('#bookmarksBtn'),
    profileBtn: $('#profileBtn'), profileEmoji: $('#profileEmoji'), menuBtn: $('#menuBtn'),
    findbar: $('#findbar'), findInput: $('#findInput'), findCount: $('#findCount'),
    bookmarksBar: $('#bookmarksBar'),
    findPrevBtn: $('#findPrevBtn'), findNextBtn: $('#findNextBtn'), findCloseBtn: $('#findCloseBtn'),
    newtabBadge: $('#newtabBadge'), newtabBadgeText: $('#newtabBadgeText'), newtabEyebrow: $('#newtabEyebrow'),
    newtabTitle: $('#newtabTitle'), newtabSubtitle: $('#newtabSubtitle'), newtabInput: $('#newtabInput'),
    newtabGo: $('#newtabGo'), ntDrop: $('#ntDrop'), ntTiles: $('#ntTiles'),
    ntBlockedToday: $('#ntBlockedToday'), ntBlockedTotal: $('#ntBlockedTotal'), ntPrivateBtn: $('#ntPrivateBtn'),
    ntPulseToday: $('#ntPulseToday'), ntPulseTotal: $('#ntPulseTotal'),
    modalRoot: $('#modalRoot'), toasts: $('#toasts')
  };

  // ---------------------------------------------------------------------------
  // Utilidades
  // ---------------------------------------------------------------------------
  const ESC_MAP = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
  const esc = (value) => String(value == null ? '' : value).replace(/[&<>"']/g, (c) => ESC_MAP[c]);
  const icon = (name, cls = '') => `<svg class="icon ${cls}" aria-hidden="true"><use href="#i-${name}"></use></svg>`;
  const nf = new Intl.NumberFormat('es-MX');

  function formatNum(n) { return nf.format(Number(n) || 0); }
  const DANGEROUS_FILE = /\.(exe|msi|msp|bat|cmd|com|scr|ps1|psm1|vbs|vbe|js|jse|wsf|wsh|hta|reg|lnk|jar|apk|pif|cpl|msc|dll|iso|img|url)$/i;
  function isDangerousFile(name) { return DANGEROUS_FILE.test(String(name || '').trim()); }
  function activeTab() { return state.tabs.find((t) => t.id === state.activeTabId) || state.tabs[0] || null; }
  function activeProfile() {
    return (state.profiles || []).find((p) => p.id === state.activeProfileId) || (state.profiles || [])[0] || { id: 'default', name: 'Principal', color: 'amber', emoji: '✦' };
  }
  function profileColorClass(color) { return `pc-${PROFILE_COLORS.includes(color) ? color : 'amber'}`; }
  function isNewtab(tab) { return !tab || !tab.url; }
  function hostOf(url) {
    try { return new URL(url).hostname.replace(/^www\./i, ''); } catch (_) { return ''; }
  }
  function monogram(title, url) {
    const host = hostOf(url) || title || '?';
    const clean = host.replace(/^[^a-z0-9áéíóúüñ]+/i, '');
    return (clean.charAt(0) || '?').toUpperCase();
  }
  function isBookmarked(url) {
    return !!url && state.bookmarks.some((b) => b.url === url);
  }
  function engines() { return (state.searchEngines && state.searchEngines.length) ? state.searchEngines : ENGINES_FALLBACK; }
  function engineById(id) { return engines().find((e) => e.id === id) || engines()[0]; }

  function timeLabel(ts) {
    try { return new Date(ts * 1000).toLocaleTimeString('es-MX', { hour: '2-digit', minute: '2-digit', hour12: false }); }
    catch (_) { return ''; }
  }
  function dateLabel(ts) {
    try { return new Date(ts * 1000).toLocaleDateString('es-MX', { day: 'numeric', month: 'short', year: 'numeric' }); }
    catch (_) { return ''; }
  }
  function dayLabel(ts) {
    const d = new Date(ts * 1000);
    const now = new Date();
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
    const day = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
    const diff = Math.round((today - day) / 86400000);
    if (diff === 0) return 'Hoy';
    if (diff === 1) return 'Ayer';
    let label;
    try {
      label = d.toLocaleDateString('es-MX', {
        weekday: 'long', day: 'numeric', month: 'long',
        year: d.getFullYear() === now.getFullYear() ? undefined : 'numeric'
      });
    } catch (_) { label = dateLabel(ts); }
    return label.charAt(0).toUpperCase() + label.slice(1);
  }

  function favHtml(item, cls = '') {
    const url = item && item.url ? item.url : '';
    if (!url) {
      return `<span class="fav ${cls}"><svg class="fav-logo" aria-hidden="true"><use href="#i-flame"></use></svg></span>`;
    }
    const fav = item.favicon && /^(https?:|data:image\/)/i.test(item.favicon)
      ? `<img class="fav-img" src="${esc(item.favicon)}" alt="" referrerpolicy="no-referrer" loading="lazy">`
      : '';
    return `<span class="fav ${cls}"><span class="mono">${esc(monogram(item.title, url))}</span>${fav}</span>`;
  }

  function hydrateFavicons(root) {
    if (!root) return;
    $$('img.fav-img', root).forEach((img) => {
      const drop = () => { if (img.parentNode) img.parentNode.removeChild(img); };
      img.addEventListener('error', drop, { once: true });
      if (img.complete && img.naturalWidth === 0) drop();
    });
  }

  function emptyState(iconName, title, text) {
    return `<div class="empty"><div class="empty-icon">${icon(iconName)}</div><h4>${esc(title)}</h4><p>${esc(text)}</p></div>`;
  }

  function keysHtml(keys) {
    return `<span class="keys">${keys.map((k) => `<kbd>${esc(k)}</kbd>`).join('')}</span>`;
  }

  // ---------------------------------------------------------------------------
  // Tema
  // ---------------------------------------------------------------------------
  function applyTheme() {
    const pref = state.settings.theme || 'dark';
    const resolved = pref === 'system'
      ? (window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light')
      : pref;
    const html = document.documentElement;
    html.dataset.theme = resolved === 'light' ? 'light' : 'dark';
    html.dataset.accent = state.settings.accent || 'amber';
    html.dataset.private = state.private ? 'true' : 'false';
    html.dataset.newtab = state.settings.newtab_style === 'minimal' ? 'minimal' : 'editorial';
    html.dataset.motion = state.settings.animations === false ? 'off' : 'on';
  }

  if (window.matchMedia) {
    try {
      window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
        if (state.settings.theme === 'system') applyTheme();
      });
    } catch (_) { /* nada */ }
  }

  // ---------------------------------------------------------------------------
  // Vistas: pestañas, barra, nueva pestaña, findbar
  // ---------------------------------------------------------------------------
  function isSheetOverlay() {
    const active = activeTab();
    return !!(ui.overlay && ui.overlay !== 'omnibox' && active && !isNewtab(active));
  }

  function updateView() {
    if (PANEL_MODE) {
      els.app.dataset.panel = 'true';
      els.app.dataset.full = 'true';
      els.app.dataset.view = 'overlay';
      els.app.dataset.sheet = 'false';
      els.stage.hidden = false;
      els.overlay.hidden = !ui.overlay;
      els.newtab.hidden = true;
      els.switcher.hidden = true;
      return;
    }
    const active = activeTab();
    const showSwitcher = !!state.switcherOpen && !ui.overlay;
    const showOverlay = !!ui.overlay;
    const localFull = !!(state.full || ui.overlay || showSwitcher);
    const showNewtab = !showOverlay && !showSwitcher && !!active && isNewtab(active);
    const sheet = (showOverlay && isSheetOverlay()) || (showSwitcher && !!active && !isNewtab(active));
    const showStage = localFull && (showOverlay || showNewtab || showSwitcher);
    els.app.dataset.full = localFull ? 'true' : 'false';
    els.app.dataset.sheet = sheet ? 'true' : 'false';
    els.app.dataset.view = showSwitcher ? 'switcher' : (showOverlay ? 'overlay' : (showNewtab ? 'newtab' : 'compact'));
    els.stage.hidden = !showStage;
    els.overlay.hidden = !showOverlay;
    els.newtab.hidden = showOverlay || showSwitcher || !showNewtab;
    els.switcher.hidden = !showSwitcher;
    syncNewtabBg(showNewtab);
  }

  function renderSwitcher() {
    if (!state.switcherOpen) {
      clearTimeout(ui.switcherTimer);
      els.switcher.hidden = true;
      els.switcher.innerHTML = '';
      return;
    }
    const tabs = state.tabs || [];
    const idx = Math.max(0, tabs.findIndex((t) => t.id === state.activeTabId));
    els.switcher.innerHTML = `
      <div class="switcher-head"><span>Cambiar de pestaña</span><span>${idx + 1} de ${tabs.length}</span></div>
      <div class="switcher-list">${tabs.map((tab, i) => {
        const active = tab.id === state.activeTabId;
        const title = isNewtab(tab) ? 'Nueva pestaña' : (tab.title || hostOf(tab.url) || 'Pestaña');
        const sub = isNewtab(tab) ? 'Nueva pestaña' : (hostOf(tab.url) || tab.url || '');
        return `<button class="switcher-item ${active ? 'active' : ''}" type="button" data-switcher-tab="${tab.id}" aria-current="${active ? 'true' : 'false'}">
          ${favHtml(isNewtab(tab) ? { url: '', title } : tab, 'switcher-fav')}
          <span class="switcher-copy"><b>${esc(title)}</b><span>${esc(sub)}</span></span>
          <span class="switcher-pos">${i + 1}</span>
        </button>`;
      }).join('')}</div>
      <div class="switcher-foot"><span><kbd>Ctrl</kbd> <kbd>Tab</kbd> siguiente</span><span><kbd>Ctrl</kbd> <kbd>⇧</kbd> <kbd>Tab</kbd> anterior</span><span>Suelta para abrir</span></div>`;
    hydrateFavicons(els.switcher);
    if (!els.switcher.hidden) {
      requestAnimationFrame(() => {
        const activeEl = $('.switcher-item.active', els.switcher);
        if (activeEl && typeof activeEl.scrollIntoView === 'function') activeEl.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
      });
    }
    clearTimeout(ui.switcherTimer);
    ui.switcherTimer = setTimeout(() => {
      if (state.switcherOpen) ipc({ cmd: 'switcher_hide' });
    }, 2400);
  }

  function renderTabs() {
    const html = state.tabs.map((tab) => {
      const active = tab.id === state.activeTabId;
      const title = isNewtab(tab) ? 'Nueva pestaña' : (tab.title || hostOf(tab.url) || 'Pestaña');
      return `<div class="tab ${active ? 'active' : ''} ${tab.loading ? 'loading' : ''}" role="tab" aria-selected="${active}" data-tab-id="${tab.id}" draggable="true" title="${esc(title)}">
        ${favHtml(isNewtab(tab) ? { url: '', title } : tab)}
        <span class="tab-title">${esc(title)}</span>
        <button class="tab-close" type="button" data-close-tab="${tab.id}" title="Cerrar pestaña (Ctrl+W)" aria-label="Cerrar ${esc(title)}">${icon('x')}</button>
      </div>`;
    }).join('');
    els.tabs.innerHTML = html;
    hydrateFavicons(els.tabs);
    const activeEl = $('.tab.active', els.tabs);
    if (activeEl && typeof activeEl.scrollIntoView === 'function') {
      activeEl.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
    els.privatePill.hidden = !state.private;
  }

  function renderToolbar(forceUrl = false) {
    const active = activeTab();
    const url = active ? active.url : '';
    const loading = !!(active && active.loading);
    const newtab = isNewtab(active);

    els.backBtn.disabled = !(active && active.canGoBack);
    els.forwardBtn.disabled = !(active && active.canGoForward);
    els.reloadIcon.setAttribute('href', loading ? '#i-stop' : '#i-reload');
    els.reloadBtn.title = loading ? 'Detener carga (Esc)' : 'Recargar (Ctrl+R)';
    els.reloadBtn.setAttribute('aria-label', loading ? 'Detener carga' : 'Recargar');
    els.reloadBtn.disabled = newtab && !loading;

    // Icono de sitio
    let iconName = 'globe';
    let iconClass = '';
    if (url) {
      if (/^https:\/\//i.test(url)) { iconName = 'lock'; iconClass = 'secure'; }
      else if (/^http:\/\//i.test(url)) { iconName = 'alert'; iconClass = 'insecure'; }
      else if (/^file:\/\//i.test(url)) { iconName = 'folder'; iconClass = 'local'; }
      else { iconName = 'globe'; iconClass = 'local'; }
    }
    els.siteIconUse.setAttribute('href', `#i-${iconName}`);
    els.siteIcon.className = `site-icon ${iconClass}`;

    if ((forceUrl || document.activeElement !== els.urlInput) && !ui.overlay) {
      els.urlInput.value = url || '';
    }
    els.urlInput.placeholder = newtab ? 'Buscar en la web o escribir una dirección' : (url || 'Buscar o escribir una dirección');

    const bookmarked = isBookmarked(url);
    els.bookmarkBtn.disabled = newtab;
    els.bookmarkBtn.classList.toggle('active', bookmarked);
    els.bookmarkBtn.title = bookmarked ? 'Quitar de favoritos (Ctrl+D)' : 'Añadir a favoritos (Ctrl+D)';
    els.bookmarkBtn.setAttribute('aria-label', bookmarked ? 'Quitar de favoritos' : 'Añadir a favoritos');

    const canRead = !!(active && (active.canReader || active.reader) && !newtab);
    els.readerBtn.hidden = !canRead;
    els.readerBtn.classList.toggle('active', !!(active && active.reader));
    els.readerBtn.title = active && active.reader ? 'Salir del modo lectura' : 'Modo lectura';
    els.readerBtn.setAttribute('aria-label', els.readerBtn.title);

    const sh = state.shield || {};
    const blocked = Number(sh.blockedOnPage || 0);
    const shieldOff = !sh.enabled || !!sh.siteException;
    els.shieldBtn.classList.toggle('has-blocks', !shieldOff && blocked > 0);
    els.shieldBtn.classList.toggle('off', shieldOff);
    els.shieldIconUse.setAttribute('href', shieldOff ? '#i-shield-off' : '#i-shield');
    els.shieldCount.hidden = !(blocked > 0 && !shieldOff);
    els.shieldCount.textContent = String(blocked);
    els.shieldBtn.title = shieldOff
      ? 'Escudo desactivado' + (sh.siteHost ? ` en ${sh.siteHost}` : '')
      : (blocked > 0 ? `${blocked} bloqueados en esta página` : 'Escudo de Vela activo');

    els.dlDot.hidden = !(state.downloads || []).some((d) => d.state === 'downloading');
    els.loadingBar.hidden = !loading;
    els.privatePill.hidden = !state.private;

    const prof = activeProfile();
    els.profileBtn.hidden = !!state.private;
    els.profileBtn.className = `profile-chip ${profileColorClass(prof.color)}`;
    els.profileEmoji.textContent = prof.emoji || '✦';
    els.profileBtn.title = `Perfil: ${prof.name}. Clic para cambiar o gestionar perfiles.`;
    els.profileBtn.setAttribute('aria-label', `Perfil activo: ${prof.name}. Gestionar perfiles`);

    if (newtab) document.title = 'Vela — Nueva pestaña';
    else if (active) document.title = `${active.title || hostOf(active.url) || 'Vela'} — Vela`;
  }

  function renderNewtab() {
    const priv = !!state.private;
    els.newtabBadge.classList.toggle('private', priv);
    $('use', els.newtabBadge)?.setAttribute('href', priv ? '#i-eye-off' : '#i-shield');
    els.newtabBadgeText.textContent = priv ? 'Ventana privada' : 'Privacidad por diseño';
    if (priv) {
      els.newtabEyebrow.textContent = 'Ventana privada';
      els.newtabTitle.innerHTML = 'Sesión <em>privada</em>.';
      els.newtabSubtitle.textContent = 'Lo que visites aquí no se guarda en tu historial ni en tus favoritos. Al cerrar esta ventana, su perfil temporal desaparece.';
    } else {
      els.newtabEyebrow.textContent = 'Tu navegador, sin ruido';
      els.newtabTitle.innerHTML = 'Navega sin <em>ruido</em>.';
      els.newtabSubtitle.textContent = 'Rápido, minimalista y privado por defecto. Sin anuncios, sin rastreadores, sin cuentas. Solo tú y la web.';
    }
    els.ntBlockedToday.textContent = formatNum(state.stats?.blockedToday || 0);
    els.ntBlockedTotal.textContent = formatNum(state.stats?.blockedTotal || 0);
    els.ntPulseToday.hidden = state.settings.show_newtab_stats === false;
    els.ntPulseTotal.hidden = state.settings.show_newtab_stats === false;
    els.ntPrivateBtn.hidden = priv;

    const showTiles = state.settings.show_top_sites !== false;
    els.ntTiles.hidden = !showTiles;
    if (!showTiles) {
      els.ntTiles.innerHTML = '';
      return;
    }
    const sites = (state.topSites || []).slice(0, 6);
    if (!sites.length) {
      const emptyText = priv
        ? 'En una ventana privada no se guardan sitios frecuentes ni historial. Lo que navegues aquí desaparece al cerrar.'
        : 'Aquí aparecerán tus sitios frecuentes y favoritos. Navega un poco y Vela los recordará solo en este equipo.';
      els.ntTiles.innerHTML = `<div class="tiles-empty">${icon(priv ? 'eye-off' : 'sparkles')}<span>${emptyText}</span></div>`;
      return;
    }
    els.ntTiles.innerHTML = sites.map((site) => {
      const host = hostOf(site.url) || '';
      let title = String(site.title || host || site.url || '').trim();
      title = title.replace(/\s+[—–|-]\s+.*$/, '').trim();
      if (!title || title.length > 26) title = host || title;
      if (title.length > 26) title = title.slice(0, 25) + '…';
      return `<button class="tile" type="button" data-url="${esc(site.url)}" title="${esc(site.title || host || site.url)}">
        ${favHtml(site, 'tile-icon')}
        <span class="tile-title">${esc(title)}</span>
      </button>`;
    }).join('');
    hydrateFavicons(els.ntTiles);
  }

  // ---------------------------------------------------------------------------
  // Fondo de la nueva pestaña (aurora, olas, partículas, estrellas, rejilla, imagen)
  // ---------------------------------------------------------------------------
  const BG_MODES = ['default', 'aurora', 'waves', 'particles', 'stars', 'grid', 'image'];
  const bgState = { raf: 0, canvas: null, ctx: null, mode: '', particles: [], w: 0, h: 0, dpr: 1, visible: false };

  function bgAccent() {
    try {
      const cs = getComputedStyle(document.documentElement);
      const a = cs.getPropertyValue('--accent').trim() || '#e8a33d';
      const b = cs.getPropertyValue('--accent-2').trim() || a;
      return [a, b];
    } catch (_) { return ['#e8a33d', '#ffd28a']; }
  }

  function newtabBgMode() {
    const s = state.settings || {};
    let mode = BG_MODES.includes(s.newtab_bg) ? s.newtab_bg : 'default';
    if (mode === 'image' && !state.hasCustomBg) mode = 'default';
    return mode;
  }

  function bgAnimationsOn() {
    if (state.settings.animations === false || state.settings.newtab_bg_animated === false) return false;
    try {
      if (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) return false;
    } catch (_) { /* nada */ }
    return true;
  }

  function stopBgLoop() {
    if (bgState.raf) cancelAnimationFrame(bgState.raf);
    bgState.raf = 0;
  }

  function seedBg(mode) {
    const w = bgState.w || 1200;
    const h = bgState.h || 800;
    const list = [];
    if (mode === 'particles') {
      const count = Math.max(26, Math.min(64, Math.round((w * h) / 26000)));
      for (let i = 0; i < count; i += 1) {
        list.push({ x: Math.random() * w, y: Math.random() * h, vx: (Math.random() - .5) * 22, vy: (Math.random() - .5) * 22, r: 1.2 + Math.random() * 2.2 });
      }
    } else if (mode === 'stars') {
      const count = Math.max(70, Math.min(200, Math.round((w * h) / 7000)));
      for (let i = 0; i < count; i += 1) {
        list.push({ x: Math.random() * w, y: Math.random() * h, r: .5 + Math.random() * 1.7, z: .3 + Math.random() * .7, phase: Math.random() * Math.PI * 2, speed: .4 + Math.random() * 1.4, vy: 2 + Math.random() * 10, vx: (Math.random() - .5) * 3 });
      }
    }
    bgState.particles = list;
    bgState.mode = mode;
  }

  function drawBgFrame() {
    const canvas = bgState.canvas;
    const ctx = bgState.ctx;
    if (!canvas || !ctx) return;
    const w = bgState.w;
    const h = bgState.h;
    if (!w || !h) return;
    const [accent, accent2] = bgAccent();
    ctx.setTransform(bgState.dpr, 0, 0, bgState.dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const pts = bgState.particles;
    if (bgState.mode === 'particles') {
      ctx.lineWidth = 1;
      for (let i = 0; i < pts.length; i += 1) {
        for (let j = i + 1; j < pts.length; j += 1) {
          const dx = pts[i].x - pts[j].x;
          const dy = pts[i].y - pts[j].y;
          const d2 = dx * dx + dy * dy;
          if (d2 < 150 * 150) {
            ctx.globalAlpha = (1 - Math.sqrt(d2) / 150) * 0.22;
            ctx.strokeStyle = accent;
            ctx.beginPath();
            ctx.moveTo(pts[i].x, pts[i].y);
            ctx.lineTo(pts[j].x, pts[j].y);
            ctx.stroke();
          }
        }
      }
      for (const p of pts) {
        ctx.globalAlpha = 0.75;
        ctx.fillStyle = p.r > 2.4 ? accent2 : accent;
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.globalAlpha = 1;
    } else if (bgState.mode === 'stars') {
      const light = document.documentElement.dataset.theme === 'light';
      for (const s of pts) {
        const tw = 0.55 + 0.45 * Math.sin(s.phase);
        const big = s.r > 1.6;
        ctx.globalAlpha = Math.min(1, (0.28 + 0.55 * s.z) * tw);
        ctx.fillStyle = big ? accent2 : (light ? accent : '#ffffff');
        if (big) { ctx.shadowColor = accent; ctx.shadowBlur = 8; }
        ctx.beginPath();
        ctx.arc(s.x, s.y, s.r * (0.8 + 0.4 * tw), 0, Math.PI * 2);
        ctx.fill();
        ctx.shadowBlur = 0;
      }
      ctx.globalAlpha = 1;
    }
  }

  function stepBg(dt) {
    const w = bgState.w;
    const h = bgState.h;
    const pts = bgState.particles;
    if (bgState.mode === 'particles') {
      for (const p of pts) {
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        if (p.x < -10) p.x = w + 10; else if (p.x > w + 10) p.x = -10;
        if (p.y < -10) p.y = h + 10; else if (p.y > h + 10) p.y = -10;
      }
    } else if (bgState.mode === 'stars') {
      for (const s of pts) {
        s.y += s.vy * s.z * dt;
        s.x += s.vx * s.z * dt;
        s.phase += s.speed * dt;
        if (s.y > h + 6) { s.y = -6; s.x = Math.random() * w; }
        if (s.x < -6) s.x = w + 6; else if (s.x > w + 6) s.x = -6;
      }
    }
  }

  function startBgLoop() {
    stopBgLoop();
    const mode = bgState.mode;
    if (!bgState.canvas || !bgState.visible || !bgAnimationsOn()) { drawBgFrame(); return; }
    let last = performance.now();
    const tick = (now) => {
      if (!bgState.visible || !bgState.canvas || bgState.mode !== mode || els.newtab.hidden || !bgAnimationsOn()) {
        bgState.raf = 0;
        return;
      }
      const dt = Math.min(0.05, Math.max(0, (now - last) / 1000));
      last = now;
      stepBg(dt);
      drawBgFrame();
      bgState.raf = requestAnimationFrame(tick);
    };
    bgState.raf = requestAnimationFrame(tick);
  }

  function setupBgCanvas(mode) {
    const canvas = bgState.canvas;
    if (!canvas) return;
    const rect = els.newtab.getBoundingClientRect();
    const w = Math.max(320, Math.round(rect.width || window.innerWidth || 1200));
    const h = Math.max(240, Math.round(rect.height || window.innerHeight || 800));
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    bgState.w = w;
    bgState.h = h;
    bgState.dpr = dpr;
    canvas.width = Math.floor(w * dpr);
    canvas.height = Math.floor(h * dpr);
    bgState.ctx = canvas.getContext('2d');
    seedBg(mode);
    drawBgFrame();
  }

  function renderNewtabBg() {
    const s = state.settings || {};
    const mode = newtabBgMode();
    const dim = Math.max(0, Math.min(80, Number(s.newtab_bg_dim) || 0));
    const rev = Number(state.newtabBgRev) || 1;
    els.newtab.dataset.bg = mode;
    els.newtab.style.setProperty('--bg-dim', String(dim / 100));
    document.documentElement.dataset.bgAnim = bgAnimationsOn() ? 'on' : 'off';
    const html = document.documentElement;
    const key = [mode, rev, s.animations !== false ? 1 : 0, s.newtab_bg_animated !== false ? 1 : 0, dim, state.hasCustomBg ? 1 : 0, html.dataset.theme || '', s.accent || ''].join('|');
    if (ui.bgKey === key) return;
    ui.bgKey = key;
    stopBgLoop();
    bgState.canvas = null;
    bgState.ctx = null;
    bgState.mode = '';
    if (mode === 'default') {
      els.newtabBg.innerHTML = '';
      return;
    }
    if (mode === 'image') {
      els.newtabBg.innerHTML = `<div class="bg-image" style="background-image:url('/newtab-bg?v=${rev}')"></div><div class="bg-dim"></div>`;
      return;
    }
    if (mode === 'particles' || mode === 'stars') {
      els.newtabBg.innerHTML = `<canvas class="bg-canvas" aria-hidden="true"></canvas><div class="bg-dim"></div>`;
      bgState.canvas = els.newtabBg.querySelector('canvas');
      setupBgCanvas(mode);
    } else if (mode === 'aurora') {
      els.newtabBg.innerHTML = `<div class="bg-aurora"><span class="blob b1"></span><span class="blob b2"></span><span class="blob b3"></span><span class="blob b4"></span></div><div class="bg-dim"></div>`;
    } else if (mode === 'waves') {
      const wave = 'M0,210 C180,150 360,270 720,210 C900,150 1080,270 1440,210 C1620,150 1800,270 2160,210 C2340,250 2520,170 2880,210 L2880,420 L0,420 Z';
      els.newtabBg.innerHTML = `<div class="bg-waves"><div class="bg-orb"></div><svg class="wave-layer w1" viewBox="0 0 2880 420" preserveAspectRatio="none" aria-hidden="true"><path d="${wave}"/></svg><svg class="wave-layer w2" viewBox="0 0 2880 420" preserveAspectRatio="none" aria-hidden="true"><path d="${wave}"/></svg><svg class="wave-layer w3" viewBox="0 0 2880 420" preserveAspectRatio="none" aria-hidden="true"><path d="${wave}"/></svg></div><div class="bg-dim"></div>`;
    } else if (mode === 'grid') {
      els.newtabBg.innerHTML = `<div class="bg-grid"><div class="grid-glow"></div><div class="grid-sun"></div><div class="grid-floor"></div></div><div class="bg-dim"></div>`;
    }
  }

  function syncNewtabBg(showNewtab) {
    bgState.visible = !!showNewtab;
    if (!showNewtab) { stopBgLoop(); return; }
    renderNewtabBg();
    if (bgState.canvas) {
      const rect = els.newtab.getBoundingClientRect();
      if (!bgState.ctx || Math.abs(rect.width - (bgState.w || 0)) > 4 || Math.abs(rect.height - (bgState.h || 0)) > 4) {
        setupBgCanvas(bgState.mode);
      }
      startBgLoop();
    }
  }

  function renderBookmarksBar() {
    if (!els.bookmarksBar) return;
    const show = state.settings.show_bookmarks_bar !== false;
    els.bookmarksBar.hidden = !show;
    if (!show) {
      els.bookmarksBar.innerHTML = '';
      return;
    }
    const list = Array.isArray(state.bookmarks) ? state.bookmarks : [];
    if (!list.length) {
      els.bookmarksBar.innerHTML = `<span class="bm-bar-empty">${icon('star')}<span>Añade tus favoritos con <kbd>Ctrl</kbd> <kbd>D</kbd> y aparecerán aquí para abrirlos con un clic.</span></span>`;
      return;
    }
    els.bookmarksBar.innerHTML = list.slice(0, 60).map((b) => {
      const title = String(b.title || hostOf(b.url) || b.url || '').trim() || b.url;
      return `<button class="bm-bar-item" type="button" data-bm-url="${esc(b.url)}" title="${esc(title)} — ${esc(b.url)}">${favHtml(b, 'bm-bar-fav')}<span class="bm-bar-title">${esc(title)}</span></button>`;
    }).join('');
    hydrateFavicons(els.bookmarksBar);
  }

  function renderFindbar() {
    els.findbar.hidden = !state.findOpen;
    if (!state.findOpen) {
      els.findCount.textContent = '';
      ui.findQuery = '';
    }
  }

  function updateFindCount() {
    if (!els.findInput.value.trim()) { els.findCount.textContent = ''; return; }
    if (!ui.findQuery) { els.findCount.textContent = '…'; return; }
    if (ui.findCount === 0) { els.findCount.textContent = 'Sin resultados'; return; }
    els.findCount.textContent = `${ui.findIndex} de ${ui.findCount}${ui.findApprox ? '+' : ''}`;
  }

  function sendFind(backwards) {
    const q = els.findInput.value;
    if (!q.trim()) {
      ui.findQuery = '';
      ui.findCount = 0;
      els.findCount.textContent = '';
      ipc({ cmd: 'find', query: '', backwards: false });
      return;
    }
    ui.findQuery = q;
    ui.findCount = 0;
    ui.findIndex = 0;
    els.findCount.textContent = 'Buscando…';
    ipc({ cmd: 'find', query: q, backwards: !!backwards });
  }

  function scheduleFind() {
    clearTimeout(ui.findTimer);
    ui.findTimer = setTimeout(() => sendFind(false), 150);
  }

  function closeFind() {
    clearTimeout(ui.findTimer);
    els.findbar.hidden = true;
    els.findCount.textContent = '';
    ui.findQuery = '';
    if (document.activeElement === els.findInput) els.findInput.blur();
    ipc({ cmd: 'find_close' });
  }

  // ---------------------------------------------------------------------------
  // Sugerencias (omnibox, nueva pestaña, paleta)
  // ---------------------------------------------------------------------------
  function looksLikeUrl(raw) {
    const s = String(raw || '').trim();
    if (!s || /\s/.test(s)) return false;
    if (/^(https?|file):\/\//i.test(s)) return true;
    if (/^about:blank$/i.test(s)) return false;
    const hostPort = s.split(/[\/?#]/)[0];
    if (/^[a-z][a-z0-9+.-]*:/i.test(hostPort) && !/^[^:]+:\d+$/.test(hostPort)) return false;
    if (hostPort.startsWith('[')) return /^\[[0-9a-f:]+\](:\d+)?$/i.test(hostPort);
    let host = hostPort;
    if (/^[^:]+:\d+$/.test(hostPort)) host = hostPort.slice(0, hostPort.lastIndexOf(':'));
    if (!host || host.length > 253) return false;
    if (host.toLowerCase() === 'localhost' || /^\d{1,3}(\.\d{1,3}){3}$/.test(host)) return true;
    const labels = host.split('.');
    if (labels.length < 2) return false;
    if (!labels.every((l) => /^[a-z0-9_](?:[a-z0-9_-]{0,61}[a-z0-9_])?$/i.test(l))) return false;
    return /^([a-z]{2,}|xn--[a-z0-9-]+)$/i.test(labels[labels.length - 1]);
  }

  function fuzzyScore(haystack, needle) {
    const hay = String(haystack || '').toLowerCase();
    const tokens = String(needle || '').toLowerCase().split(/\s+/).filter(Boolean);
    if (!tokens.length) return 0;
    let score = 0;
    let pos = 0;
    for (const token of tokens) {
      const idx = hay.indexOf(token, pos);
      if (idx === -1) return 0;
      score += 100 - Math.min(60, idx) + token.length * 2;
      if (idx === 0 || /[\s/._-]/.test(hay.charAt(idx - 1))) score += 18;
      pos = idx + token.length;
    }
    return score;
  }

  function bangInfo(q) {
    const m = /^!([a-z]+)(?:\s+([\s\S]*))?$/i.exec(String(q || '').trim());
    if (!m) return null;
    const engineId = BANGS[m[1].toLowerCase()];
    if (!engineId) return null;
    return { engine: engineById(engineId), query: (m[2] || '').trim(), homeOnly: !(m[2] || '').trim() };
  }

  function webActionItem(q) {
    const trimmed = String(q || '').trim();
    const engine = engineById(state.settings.search_engine);
    if (looksLikeUrl(trimmed)) {
      return { kind: 'url', group: 'Web', title: `Ir a ${trimmed}`, subtitle: 'Abrir dirección', icon: 'arrow-up-right', go: trimmed, kindLabel: 'Abrir' };
    }
    const bang = bangInfo(trimmed);
    if (bang && bang.homeOnly) {
      return { kind: 'url', group: 'Web', title: `Abrir ${bang.engine.name}`, subtitle: bang.engine.home_url || 'Ir al sitio', icon: 'arrow-up-right', go: trimmed, kindLabel: 'Abrir' };
    }
    if (bang) {
      return { kind: 'search', group: 'Web', title: `Buscar «${bang.query}» en ${bang.engine.name}`, subtitle: `Bang !${trimmed.slice(1).split(/\s+/)[0]}`, icon: 'search', go: trimmed, kindLabel: 'Buscar' };
    }
    return { kind: 'search', group: 'Web', title: `Buscar «${trimmed}»`, subtitle: `Buscar en ${engine.name}`, icon: 'search', go: trimmed, kindLabel: 'Buscar' };
  }

  function addMatching(items, seen, kind, group, kindLabel, list, query, max) {
    let added = 0;
    for (const it of list) {
      if (added >= max) break;
      if (!it || !it.url) continue;
      const title = it.title || hostOf(it.url) || it.url;
      const score = fuzzyScore(`${title} ${it.url}`, query);
      if (!score) continue;
      if (seen.has(it.url)) continue;
      seen.add(it.url);
      items.push({
        kind, group, kindLabel, title, subtitle: hostOf(it.url) || it.url, url: it.url,
        favicon: it.favicon, go: it.url, tabId: it.id, score
      });
      added += 1;
    }
  }

  function buildSuggestions(rawQuery) {
    const q = String(rawQuery || '').trim();
    const items = [];
    const seen = new Set();

    if (!q) {
      const st = state.settings || {};
      if (st.suggest_sites !== false) {
        for (const s of (state.topSites || []).slice(0, 5)) {
          if (!s.url || seen.has(s.url)) continue;
          seen.add(s.url);
          items.push({ kind: 'site', group: 'Frecuentes', kindLabel: 'Sitio', title: s.title || hostOf(s.url), subtitle: hostOf(s.url), url: s.url, favicon: s.favicon, go: s.url });
        }
      }
      if (st.suggest_tabs !== false) {
        for (const t of state.tabs) {
          if (items.length >= 9) break;
          if (t.id === state.activeTabId || !t.url || seen.has(t.url)) continue;
          seen.add(t.url);
          items.push({ kind: 'tab', group: 'Pestañas abiertas', kindLabel: 'Pestaña', title: t.title || hostOf(t.url), subtitle: hostOf(t.url), url: t.url, favicon: t.favicon, tabId: t.id, go: t.url });
        }
      }
      return items;
    }

    const head = webActionItem(q);
    const rest = [];
    const st = state.settings || {};
    if (st.suggest_tabs !== false) addMatching(rest, seen, 'tab', 'Pestañas abiertas', 'Pestaña', state.tabs.filter((t) => t.id !== state.activeTabId && t.url), q, 3);
    if (st.suggest_bookmarks !== false) addMatching(rest, seen, 'bookmark', 'Favoritos', 'Favorito', [...(state.bookmarks || [])].reverse(), q, 3);
    if (st.suggest_history !== false) addMatching(rest, seen, 'history', 'Historial', 'Historial', state.history || [], q, 5);
    if (st.suggest_sites !== false) addMatching(rest, seen, 'site', 'Sitios frecuentes', 'Sitio', state.topSites || [], q, 3);
    rest.sort((a, b) => (b.score || 0) - (a.score || 0));
    // Reagrupa por secciones para que nunca se repita una etiqueta de grupo.
    const order = ['Pestañas abiertas', 'Favoritos', 'Historial', 'Sitios frecuentes'];
    rest.sort((a, b) => order.indexOf(a.group) - order.indexOf(b.group));
    return [head, ...rest].slice(0, 10);
  }

  function suggestIconHtml(item) {
    if (['site', 'bookmark', 'history', 'tab'].includes(item.kind)) {
      return favHtml(item, 'suggest-icon');
    }
    const danger = item.icon === 'trash' || item.icon === 'power';
    return `<span class="suggest-icon action ${danger ? 'danger' : ''}">${icon(item.icon || (item.kind === 'url' ? 'arrow-up-right' : 'search'))}</span>`;
  }

  function renderSuggestItems(items, selected, opts = {}) {
    if (!items || !items.length) {
      return `<div class="suggest-empty">${esc(opts.empty || 'Sin sugerencias.')}</div>`;
    }
    const attr = opts.indexAttr || 'data-suggest-index';
    let html = '';
    let group = null;
    items.forEach((it, i) => {
      if (it.group && it.group !== group) {
        group = it.group;
        html += `<div class="suggest-group">${esc(group)}</div>`;
      }
      const right = it.hint ? `<kbd>${esc(it.hint)}</kbd>` : `<span class="suggest-kind">${esc(it.kindLabel || '')}</span>`;
      html += `<button class="suggest-item ${i === selected ? 'selected' : ''} ${it.disabled ? 'disabled' : ''}" type="button" ${attr}="${i}"${it.disabled ? ' disabled' : ''}>
        ${suggestIconHtml(it)}
        <span class="suggest-body"><span class="suggest-title">${esc(it.title)}</span><span class="suggest-sub">${esc(it.subtitle || '')}</span></span>
        ${right}
      </button>`;
    });
    return html;
  }

  function renderSuggestList(items, selected, opts = {}) {
    return `<div class="suggest-list">${renderSuggestItems(items, selected, opts)}</div>`;
  }

  function updateSelected(container, attr, index) {
    if (!container) return;
    const current = container.querySelector('.suggest-item.selected');
    if (current) current.classList.remove('selected');
    const next = container.querySelector(`[${attr}="${index}"]`);
    if (next) {
      next.classList.add('selected');
      if (typeof next.scrollIntoView === 'function') next.scrollIntoView({ block: 'nearest' });
    }
  }

  // ---------------------------------------------------------------------------
  // Overlay: apertura/cierre y paneles
  // ---------------------------------------------------------------------------
  function schedulePanelSize() {
    if (!PANEL_MODE || !ui.overlay || ui.overlay === 'omnibox') return;
    requestAnimationFrame(() => {
      const name = ui.overlay;
      if (!name || name === 'omnibox') return;
      const shell = document.querySelector('#panel .panel-shell');
      if (!shell) return;
      const head = shell.querySelector('.panel-head');
      const body = shell.querySelector('.panel-body');
      const natural = Math.ceil((head ? head.offsetHeight : 0) + (body ? body.scrollHeight : 0) + 2);
      const size = PANEL_SIZES[name] || PANEL_SIZES.default;
      const w = size[0];
      const h = Math.max(150, natural);
      const last = ui.lastPanelReq;
      if (last && last.w === w && Math.abs(last.h - h) <= 2) return;
      ui.lastPanelReq = { w, h };
      ipc({ cmd: 'panel_size', w, h });
    });
  }

  function openOverlay(name, opts = {}) {
    if (!name) return;
    const size = PANEL_SIZES[name] || PANEL_SIZES.default;
    const panelMsg = { cmd: 'overlay', open: true, panel: name, sheet: name !== 'omnibox', w: size[0], h: size[1], section: opts.section || null, create: !!opts.create };
    if (!PANEL_MODE) {
      const active = activeTab();
      // Sobre una página, los paneles se abren en su propio WebView flotante:
      // la interfaz principal conserva pestañas, barra y página.
      if (name !== 'omnibox' && active && !isNewtab(active)) {
        ipc(panelMsg);
        return;
      }
    }
    const prev = ui.overlay;
    ui.overlay = name;
    ui.overlayHoldUntil = Date.now() + 650;
    if (name === 'commands') { ui.cmdQuery = ''; ui.cmdIndex = 0; }
    if (name === 'history') ui.histQuery = '';
    if (name === 'bookmarks') ui.bmQuery = '';
    if (name === 'settings') ui.settingsSection = opts.section || null;
    if (name === 'profiles') {
      ui.editingProfile = null;
      if (!ui.newEmoji) ui.newEmoji = '🚀';
      if (!ui.newColor) ui.newColor = 'sky';
      ipc({ cmd: 'get_profiles' });
    }
    if (name === 'import') {
      ui.importSources = null;
      ui.importDone = {};
    }
    ui.openCreateProfile = !!opts.create;
    if (name === 'history' || name === 'bookmarks' || name === 'commands') ipc({ cmd: 'get_history' });
    if (name === 'omnibox') closeNewtabDrop();
    if (!state.overlayOpen || prev !== name) ipc(panelMsg);
    renderOverlay({ focus: true, select: opts.select !== false });
    if (name === 'import') ipc({ cmd: 'get_import_sources' });
    updateView();
  }

  function closeOverlayLocal() {
    ui.overlay = null;
    els.omniPanel.hidden = true;
    els.panel.hidden = true;
    els.omniPanel.innerHTML = '';
    els.panel.innerHTML = '';
    if (document.activeElement === els.urlInput) els.urlInput.blur();
    updateView();
  }

  function closeOverlay() {
    const had = !!ui.overlay;
    closeOverlayLocal();
    if (had) ipc({ cmd: 'overlay', open: false });
  }

  function renderOverlay(opts = {}) {
    if (!ui.overlay) {
      els.omniPanel.hidden = true;
      els.panel.hidden = true;
      return;
    }
    if (ui.overlay === 'omnibox') {
      els.panel.hidden = true;
      els.panel.innerHTML = '';
      els.omniPanel.hidden = false;
      renderOmniPanel(true);
      if (opts.focus && opts.select !== false) {
        requestAnimationFrame(() => {
          if (ui.overlay !== 'omnibox') return;
          els.urlInput.focus();
          els.urlInput.select();
        });
      }
    } else {
      els.omniPanel.hidden = true;
      els.omniPanel.innerHTML = '';
      els.panel.hidden = false;
      renderPanel(ui.overlay, opts);
    }
    updateView();
    if (PANEL_MODE) {
      schedulePanelSize();
      setTimeout(schedulePanelSize, 120);
    }
  }

  function renderOmniPanel(reset = true) {
    if (ui.overlay !== 'omnibox') return;
    const q = els.urlInput.value;
    if (reset || q !== ui.omniQuery) {
      ui.omniQuery = q;
      ui.omniIndex = 0;
    }
    ui.omniItems = buildSuggestions(q);
    if (ui.omniIndex >= ui.omniItems.length) ui.omniIndex = 0;
    const list = renderSuggestList(ui.omniItems, ui.omniIndex, { empty: 'Escribe una dirección o busca en la web.' });
    els.omniPanel.innerHTML = `
      <div class="omni-head">
        <span>${q.trim() ? 'Sugerencias' : 'Continúa donde lo dejaste'}</span>
        <span class="esc-hint"><kbd>Esc</kbd> volver a la página</span>
      </div>
      ${list}
      <div class="omni-tips">
        <span><kbd>↑</kbd><kbd>↓</kbd> navegar</span>
        <span><kbd>↵</kbd> abrir</span>
        <span><kbd>Ctrl</kbd> <kbd>↵</kbd> nueva pestaña</span>
        <span><kbd>!</kbd>w Wikipedia · <kbd>!</kbd>gh GitHub · <kbd>!</kbd>yt YouTube</span>
      </div>`;
    hydrateFavicons(els.omniPanel);
  }

  function navigateText(text) {
    const t = String(text || '').trim();
    if (!t) return;
    closeNewtabDrop();
    if (ui.overlay) closeOverlayLocal();
    els.newtabInput.value = '';
    els.urlInput.blur();
    ipc({ cmd: 'navigate', text: t });
  }

  function runSuggestion(item, event) {
    if (!item) return;
    const mod = !!(event && (event.ctrlKey || event.metaKey));
    if (item.kind === 'tab') {
      closeNewtabDrop();
      closeOverlayLocal();
      ipc({ cmd: 'activate_tab', id: item.tabId });
      return;
    }
    if (mod) {
      if (item.url) {
        closeNewtabDrop();
        closeOverlayLocal();
        ipc({ cmd: 'new_tab', url: item.url, activate: false });
      } else {
        closeNewtabDrop();
        closeOverlayLocal();
        ipc({ cmd: 'new_tab', url: item.go || '', activate: true });
      }
      return;
    }
    navigateText(item.go || item.url || '');
  }

  // ---------------------------------------------------------------------------
  // Paneles
  // ---------------------------------------------------------------------------
  function panelClass(name) {
    switch (name) {
      case 'commands': return 'panel-narrow';
      case 'menu': return 'panel-menu';
      case 'settings': case 'shield': case 'about': case 'import': return 'panel-mid';
      default: return 'panel-wide';
    }
  }

  function panelShell({ kicker, title, desc, body }) {
    return `<div class="panel-shell">
      <div class="panel-head">
        <div>
          <div class="panel-kicker">${esc(kicker)}</div>
          <h2>${esc(title)}</h2>
          <p>${esc(desc)}</p>
        </div>
        <button class="icon-btn panel-close" type="button" data-action="close-overlay" title="Cerrar (Esc)" aria-label="Cerrar panel">${icon('x')}</button>
      </div>
      <div class="panel-body">${body}</div>
    </div>`;
  }

  function renderPanel(name, opts = {}) {
    els.panel.className = `panel ${panelClass(name)}`;
    if (name === 'commands') { renderCommandsPanel(opts); return; }
    let html = '';
    switch (name) {
      case 'history': html = historyPanelHtml(); break;
      case 'bookmarks': html = bookmarksPanelHtml(); break;
      case 'downloads': html = downloadsPanelHtml(); break;
      case 'settings': html = settingsPanelHtml(); break;
      case 'shield': html = shieldPanelHtml(); break;
      case 'menu': html = menuPanelHtml(); break;
      case 'shortcuts': html = shortcutsPanelHtml(); break;
      case 'about': html = aboutPanelHtml(); break;
      case 'profiles': html = profilesPanelHtml(); break;
      case 'import': html = importPanelHtml(); break;
      default: html = '';
    }
    els.panel.innerHTML = html;
    hydrateFavicons(els.panel);
    if (name === 'history') {
      renderHistoryList();
      if (opts.focus) requestAnimationFrame(() => { const inp = $('#histSearch'); if (inp) { inp.focus(); inp.setSelectionRange(inp.value.length, inp.value.length); } });
    } else if (name === 'bookmarks') {
      renderBookmarksList();
      if (opts.focus) requestAnimationFrame(() => { const inp = $('#bmSearch'); if (inp) { inp.focus(); inp.setSelectionRange(inp.value.length, inp.value.length); } });
    } else if (name === 'settings' && ui.settingsSection) {
      const section = ui.settingsSection;
      ui.settingsSection = null;
      requestAnimationFrame(() => {
        const target = section === 'updates' ? $('#settings-updates') : (section === 'privacy' ? $('#settings-privacy') : null);
        if (target && typeof target.scrollIntoView === 'function') target.scrollIntoView({ block: 'start', behavior: 'smooth' });
      });
    } else if (name === 'profiles' && ui.openCreateProfile) {
      ui.openCreateProfile = false;
      requestAnimationFrame(() => {
        const input = $('#newProfileName');
        if (input) {
          input.focus();
          const form = $('#newProfileForm');
          if (form && typeof form.scrollIntoView === 'function') form.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
        }
      });
    }
  }

  // ---- Historial ------------------------------------------------------------
  function historyPanelHtml() {
    const total = (state.history || []).length;
    return panelShell({
      kicker: 'Tu memoria local',
      title: 'Historial',
      desc: 'Las páginas que visitas se guardan solo en este equipo. Nada viaja a la nube y puedes borrar cualquier rastro cuando quieras.',
      body: `<div class="panel-toolbar">
          <label class="field">${icon('search')}<input id="histSearch" type="text" autocomplete="off" spellcheck="false" placeholder="Filtrar por título o dirección…" value="${esc(ui.histQuery)}" aria-label="Filtrar historial"></label>
          <button class="btn ghost danger" type="button" data-action="clear-history" ${total ? '' : 'disabled'}>${icon('trash')} Limpiar historial</button>
        </div>
        <div id="histList"></div>`
    });
  }

  function renderHistoryList() {
    const host = $('#histList');
    if (!host) return;
    const q = ui.histQuery.trim().toLowerCase();
    let items = state.history || [];
    if (q) {
      items = items.filter((h) => {
        const hay = `${h.title || ''} ${h.url || ''}`.toLowerCase();
        return hay.includes(q);
      });
    }
    if (!items.length) {
      host.innerHTML = emptyState('clock', q ? 'Sin coincidencias' : 'Aún no hay historial', q ? 'Prueba con otras palabras o borra el filtro.' : 'Las páginas que visites aparecerán aquí, agrupadas por día. Solo tú puedes verlas.');
      return;
    }
    const shown = items.slice(0, MAX_HISTORY_ROWS);
    let html = '';
    let lastDay = '';
    for (const h of shown) {
      const day = dayLabel(h.visited_at);
      if (day !== lastDay) { html += `<div class="hist-date">${esc(day)}</div>`; lastDay = day; }
      const title = h.title || hostOf(h.url) || h.url;
      const visits = h.visit_count > 1 ? `${h.visit_count} visitas` : '1 visita';
      html += `<div class="list-row">
        <button class="row-main" type="button" data-action="open-url" data-url="${esc(h.url)}" title="${esc(h.url)}">
          ${favHtml(h, 'row-favicon')}
          <span class="row-text">
            <span class="row-title">${esc(title)}</span>
            <span class="row-sub"><span class="host">${esc(hostOf(h.url))}</span><span class="sep">·</span><span>${esc(visits)}</span></span>
          </span>
        </button>
        <span class="row-time">${esc(timeLabel(h.visited_at))}</span>
        <button class="icon-btn sm row-del" type="button" data-action="delete-history" data-id="${esc(h.id)}" title="Eliminar del historial" aria-label="Eliminar ${esc(title)} del historial">${icon('trash')}</button>
      </div>`;
    }
    if (items.length > MAX_HISTORY_ROWS) {
      html += `<div class="more-note">Mostrando ${MAX_HISTORY_ROWS} de ${items.length} coincidencias. Filtra para afinar la búsqueda.</div>`;
    }
    host.innerHTML = html;
    hydrateFavicons(host);
  }

  // ---- Favoritos ------------------------------------------------------------
  function bookmarksPanelHtml() {
    const active = activeTab();
    const canAdd = !!(active && active.url && !isBookmarked(active.url));
    return panelShell({
      kicker: 'Guardados para después',
      title: 'Favoritos',
      desc: 'Tus sitios de confianza, siempre a mano. También aparecen como accesos directos en la nueva pestaña.',
      body: `<div class="panel-toolbar">
          <label class="field">${icon('search')}<input id="bmSearch" type="text" autocomplete="off" spellcheck="false" placeholder="Filtrar favoritos…" value="${esc(ui.bmQuery)}" aria-label="Filtrar favoritos"></label>
          <button class="btn" type="button" data-action="add-bookmark-current" ${canAdd ? '' : 'disabled'}>${icon('star')} Añadir pestaña actual</button>
        </div>
        <div id="bmList"></div>`
    });
  }

  function renderBookmarksList() {
    const host = $('#bmList');
    if (!host) return;
    const q = ui.bmQuery.trim().toLowerCase();
    let items = [...(state.bookmarks || [])].reverse();
    if (q) items = items.filter((b) => `${b.title || ''} ${b.url || ''}`.toLowerCase().includes(q));
    if (!items.length) {
      host.innerHTML = emptyState('bookmark', q ? 'Sin coincidencias' : 'Aún no tienes favoritos', q ? 'Prueba con otras palabras.' : 'Pulsa la estrella de la barra de direcciones o Ctrl+D en cualquier página para guardarla aquí.');
      return;
    }
    host.innerHTML = items.map((b) => {
      const title = b.title || hostOf(b.url) || b.url;
      return `<div class="list-row">
        <button class="row-main" type="button" data-action="open-url" data-url="${esc(b.url)}" title="${esc(b.url)}">
          ${favHtml(b, 'row-favicon')}
          <span class="row-text">
            <span class="row-title">${esc(title)}</span>
            <span class="row-sub"><span class="host">${esc(hostOf(b.url))}</span><span class="sep">·</span><span>Guardado ${esc(dateLabel(b.added_at))}</span></span>
          </span>
        </button>
        <button class="icon-btn sm row-del" type="button" data-action="delete-bookmark" data-id="${esc(b.id)}" title="Quitar de favoritos" aria-label="Quitar ${esc(title)} de favoritos">${icon('trash')}</button>
      </div>`;
    }).join('');
    hydrateFavicons(host);
  }

  // ---- Descargas ------------------------------------------------------------
  function downloadsPanelHtml() {
    const items = state.downloads || [];
    const hasAny = items.length > 0;
    let body = '';
    if (!items.length) {
      body = emptyState('download', 'Sin descargas todavía', 'Cuando descargues un archivo, aparecerá aquí. Se guarda directamente en tu carpeta de Descargas, sin pasar por servidores de terceros.');
    } else {
      body = items.map((d) => {
        const stateLabel = d.state === 'done' ? 'Completada' : (d.state === 'failed' ? 'Fallida' : 'Descargando');
        const sub = `${hostOf(d.url) || 'archivo'} · ${timeLabel(d.finished_at || d.started_at)}`;
        return `<div class="list-row">
          <div class="download-icon">${icon('download')}</div>
          <div class="row-text">
            <span class="row-title" title="${esc(d.path || d.filename)}">${esc(d.filename)}</span>
            <span class="row-sub"><span class="host">${esc(sub)}</span></span>
          </div>
          <span class="pill ${esc(d.state)}">${esc(stateLabel)}</span>
          ${isDangerousFile(d.filename) ? `<span class="pill failed" title="Archivo ejecutable o script: ábrelo solo si confías en el sitio">Precaución</span>` : ''}
          ${d.state === 'done' ? `<button class="btn row-action" type="button" data-action="open-download" data-id="${esc(d.id)}">Abrir</button>` : ''}
        </div>`;
      }).join('');
    }
    return panelShell({
      kicker: 'Archivos',
      title: 'Descargas',
      desc: 'Tus archivos van directo a la carpeta Descargas de Windows. Vela solo lleva la lista; no sube nada a ningún servidor.',
      body: `<div class="panel-toolbar">
          <button class="btn" type="button" data-action="open-downloads-folder">${icon('folder')} Abrir carpeta de descargas</button>
          <span class="spacer"></span>
          <button class="btn ghost danger" type="button" data-action="clear-downloads" ${hasAny ? '' : 'disabled'}>${icon('trash')} Limpiar lista</button>
        </div>
        <div>${body}</div>`
    });
  }

  // ---- Ajustes --------------------------------------------------------------
  function toggleRow(key, title, desc) {
    const on = !!state.settings[key];
    return `<div class="toggle-row">
      <div class="toggle-copy"><b>${esc(title)}</b><span>${esc(desc)}</span></div>
      <button class="switch ${on ? 'on' : ''}" type="button" role="switch" aria-checked="${on}" aria-label="${esc(title)}" data-action="toggle-setting" data-key="${esc(key)}"><span class="switch-thumb"></span></button>
    </div>`;
  }

  function updaterCardHtml() {
    const u = Object.assign({}, DEFAULT_UPDATE, state.update || {});
    const cur = u.currentVersion || state.version || '';
    const latest = u.latestVersion || '';
    const status = u.status || 'idle';
    const sizeTxt = u.assetSize ? `${(u.assetSize / 1048576).toFixed(1)} MB` : '';
    const dllMode = u.mode === 'dll';
    let tone = 'idle';
    let headline = 'Comprobando si hay una versión nueva en GitHub.';
    let detail = '';
    let actions = '';
    if (status === 'checking') {
      tone = 'busy'; headline = 'Buscando actualizaciones en GitHub…'; detail = 'Comprobando la última release publicada.';
    } else if (status === 'available') {
      tone = 'available'; headline = `Nueva versión ${esc(latest)} disponible`; detail = `Tienes la ${esc(cur)}. ${dllMode ? 'Se descargará vela.dll' : 'Se descargará el ZIP portable'}${sizeTxt ? ` (${sizeTxt})` : ''}.`;
      if (u.canSelfUpdate) actions += `<button class="btn primary" type="button" data-action="download-update">${icon('download')} Descargar e instalar</button>`;
      else detail += ' Esta release no incluye el archivo adecuado para tu modo; descárgala manualmente desde GitHub.';
    } else if (status === 'downloading') {
      tone = 'busy'; headline = `Descargando Vela ${esc(latest)}…`; detail = 'La descarga se hace directamente desde GitHub Releases.';
    } else if (status === 'ready') {
      tone = 'ready'; headline = `Vela ${esc(latest)} lista para instalar`; detail = dllMode ? 'Se reemplazará vela.dll y se abrirá Vela con la nueva versión. Tu perfil y tus datos se conservan.' : 'Se reemplazará Vela.exe y se reiniciará el navegador. Tus perfiles y datos se conservan.';
      actions += `<button class="btn primary" type="button" data-action="apply-update">${icon('refresh')} Reiniciar e instalar</button>`;
    } else if (status === 'applying') {
      tone = 'busy'; headline = 'Aplicando la actualización…'; detail = 'Vela se reiniciará en unos segundos.';
    } else if (status === 'uptodate') {
      tone = 'ok'; headline = `Estás al día · Vela ${esc(latest || cur)}`; detail = 'No hay versiones más recientes publicadas en GitHub.';
    } else if (status === 'error') {
      tone = 'error'; headline = 'No se pudo comprobar la actualización'; detail = u.error || 'Revisa tu conexión e inténtalo de nuevo.';
    } else {
      detail = state.settings.auto_check_updates === false ? 'La comprobación automática está desactivada; puedes buscar manualmente cuando quieras.' : 'Aún no se ha comprobado.';
    }
    const busy = status === 'checking' || status === 'downloading' || status === 'applying';
    const notes = (status === 'available' || status === 'ready') && u.notes ? `<div class="update-notes">${esc(u.notes)}</div>` : '';
    if (!actions.includes('check-updates')) {
      actions += `<button class="btn ${status === 'error' || status === 'idle' ? 'primary' : 'ghost'}" type="button" data-action="check-updates" ${busy ? 'disabled' : ''}>${icon('refresh')} ${status === 'error' ? 'Reintentar' : 'Buscar actualizaciones'}</button>`;
    }
    if (u.htmlUrl && (status === 'available' || status === 'ready' || status === 'downloading')) {
      actions += `<button class="btn ghost" type="button" data-action="open-external" data-url="${esc(u.htmlUrl)}">${icon('external')} Ver release</button>`;
    }
    const modeChip = dllMode ? '<span class="chip">Lanzador local · vela.dll</span>' : '<span class="chip">Vela.exe portable</span>';
    return `<section class="setting-card wide" id="settings-updates">
      <div class="update-top">
        <div>
          <h3>Actualizaciones</h3>
          <p>Vela comprueba las releases publicadas en GitHub y se actualiza sola: descarga, reemplaza el ejecutable y se reinicia conservando tus perfiles y datos.</p>
        </div>
        <div class="tech-chips">${modeChip}<span class="chip">Versión ${esc(cur)}</span></div>
      </div>
      <div class="update-status ${tone}">
        <span class="update-dot" aria-hidden="true"></span>
        <div class="update-status-copy"><b>${headline}</b><span>${esc(detail)}</span></div>
      </div>
      ${notes}
      <div class="actions-row">${actions}</div>
      <div class="settings-divider"></div>
      ${toggleRow('auto_check_updates', 'Buscar actualizaciones automáticamente', 'Comprueba GitHub Releases al abrir Vela. Es la única conexión de red propia de Vela (api.github.com / github.com); no envía datos tuyos ni telemetría.')}
    </section>`;
  }

  function bgChoicesHtml() {
    const cur = newtabBgMode();
    const rev = Number(state.newtabBgRev) || 1;
    const opts = [
      ['default', 'Degradado', 'bg-thumb-default'],
      ['aurora', 'Aurora', 'bg-thumb-aurora'],
      ['waves', 'Olas', 'bg-thumb-waves'],
      ['particles', 'Partículas', 'bg-thumb-particles'],
      ['stars', 'Estrellas', 'bg-thumb-stars'],
      ['grid', 'Rejilla', 'bg-thumb-grid'],
      ['image', 'Imagen propia', 'bg-thumb-image']
    ];
    return `<div class="bg-choices" role="group" aria-label="Fondo de la nueva pestaña">${opts.map(([id, label, cls]) => {
      const active = cur === id;
      const inline = id === 'image' && state.hasCustomBg ? ` style="background-image:url('/newtab-bg?v=${rev}')"` : '';
      return `<button class="bg-choice ${active ? 'active' : ''}" type="button" data-action="choose-bg-option" data-bg="${id}" aria-pressed="${active}" title="${esc(label)}">
        <span class="bg-thumb ${cls}"${inline}></span>
        <span class="bg-choice-label">${esc(label)}</span>
      </button>`;
    }).join('')}</div>`;
  }

  function settingsPanelHtml() {
    const s = state.settings;
    const themes = [['dark', 'Oscuro', 'moon'], ['light', 'Claro', 'sun'], ['system', 'Sistema', 'monitor']];
    const accents = [['amber', 'Ámbar'], ['mint', 'Menta'], ['sky', 'Cielo'], ['rose', 'Rosa'], ['violet', 'Violeta']];
    const opts = engines().map((e) => `<option value="${esc(e.id)}" ${s.search_engine === e.id ? 'selected' : ''}>${esc(e.name)}</option>`).join('');
    const prof = activeProfile();
    const effDir = state.downloadDirEffective || 'Carpeta Descargas de Windows';
    const body = `<div class="settings-grid">
      <section class="setting-card">
        <h3>Apariencia</h3>
        <p>Elige cómo se siente Vela. El cambio se aplica al instante en toda la interfaz.</p>
        <div class="field-label">Tema</div>
        <div class="segmented" role="group" aria-label="Tema">
          ${themes.map(([id, label, ic]) => `<button type="button" class="${s.theme === id ? 'active' : ''}" data-action="set-setting" data-key="theme" data-value="${id}" aria-pressed="${s.theme === id}">${icon(ic)} ${esc(label)}</button>`).join('')}
        </div>
        <div class="field-label">Color de acento</div>
        <div class="swatches" role="group" aria-label="Color de acento">
          ${accents.map(([id, label]) => `<button type="button" class="swatch ${s.accent === id ? 'active' : ''}" data-accent="${id}" data-action="set-setting" data-key="accent" data-value="${id}" title="${esc(label)}" aria-label="Acento ${esc(label)}" aria-pressed="${s.accent === id}">${icon('check')}</button>`).join('')}
        </div>
        <div class="field-label">Nueva pestaña</div>
        <div class="segmented" role="group" aria-label="Estilo de nueva pestaña">
          <button type="button" class="${s.newtab_style !== 'minimal' ? 'active' : ''}" data-action="set-setting" data-key="newtab_style" data-value="editorial" aria-pressed="${s.newtab_style !== 'minimal'}">${icon('sparkles')} Editorial</button>
          <button type="button" class="${s.newtab_style === 'minimal' ? 'active' : ''}" data-action="set-setting" data-key="newtab_style" data-value="minimal" aria-pressed="${s.newtab_style === 'minimal'}">${icon('minus')} Minimalista</button>
        </div>
        <div class="settings-divider"></div>
        ${toggleRow('animations', 'Animaciones de interfaz', 'Transiciones suaves en paneles, pestañas y botones. Desactívalas si prefieres una respuesta instantánea.')}
        ${toggleRow('show_bookmarks_bar', 'Barra de favoritos', 'Muestra tus favoritos debajo de la barra de direcciones para abrirlos con un clic. Ctrl+clic o clic central los abre en una pestaña nueva.')}
      </section>

      <section class="setting-card wide" id="settings-daily">
        <h3>Navegador predeterminado y copias de seguridad</h3>
        <p>Haz que los enlaces de otras aplicaciones (WhatsApp, Discord, Word, correo…) se abran en Vela y guarda una copia de tus favoritos y datos.</p>
        <div class="actions-row">
          <button class="btn primary" type="button" data-action="set-default-browser">${icon('monitor')} Establecer Vela como predeterminado</button>
          <button class="btn" type="button" data-action="export-bookmarks">${icon('download')} Exportar favoritos (HTML)</button>
          <button class="btn" type="button" data-action="export-backup">${icon('folder')} Copia de seguridad (.zip)</button>
        </div>
        <p class="mini-note">Windows no permite que una app se ponga como predeterminada sola: se abrirá Configuración → Aplicaciones → Aplicaciones predeterminadas; elige «Vela» para HTTP y HTTPS (con el MSI normal o con el lanzador local ya aparece en la lista). La exportación abre un diálogo para elegir dónde guardar.</p>
      </section>

      <section class="setting-card">
        <h3>Búsqueda y sugerencias</h3>
        <p>El motor que Vela usa cuando escribes una frase en lugar de una dirección.</p>
        <label class="select-wrap">
          <select data-setting-select="search_engine" aria-label="Motor de búsqueda predeterminado">${opts}</select>
          ${icon('chevron-down')}
        </label>
        <p class="hint">Bangs rápidos: <kbd>!g</kbd> Google · <kbd>!w</kbd> Wikipedia · <kbd>!gh</kbd> GitHub · <kbd>!yt</kbd> YouTube · <kbd>!ddg</kbd> DuckDuckGo.</p>
        <div class="field-label">Sugerencias locales en la barra</div>
        <div class="toggle-grid">
          ${toggleRow('suggest_tabs', 'Pestañas abiertas', 'Sugiere pestañas que ya tienes abiertas.')}
          ${toggleRow('suggest_bookmarks', 'Favoritos', 'Busca entre tus sitios guardados.')}
          ${toggleRow('suggest_history', 'Historial', 'Recupera páginas que visitaste antes.')}
          ${toggleRow('suggest_sites', 'Sitios frecuentes', 'Muestra tus accesos más usados.')}
        </div>
      </section>

      <section class="setting-card wide" id="settings-privacy">
        <h3>Privacidad y seguridad</h3>
        <p>Protección activa desde el primer segundo, sin configuraciones eternas ni complementos que espiar.</p>
        ${toggleRow('shield_enabled', 'Escudo de Vela', 'Bloquea anuncios y rastreadores con una lista local de dominios. Puedes desactivarlo por sitio desde el escudo.')}
        ${toggleRow('strict_tracking', 'Prevención de rastreo estricta', 'Capa adicional de WebView2 que limita rastreadores entre sitios. Si alguna página se comporta raro, pruébala en modo equilibrado.')}
        ${toggleRow('send_dnt', 'Enviar DNT y Sec-GPC', 'Pide a los sitios que no te rastreen mediante las cabeceras Do Not Track y Global Privacy Control.')}
        ${toggleRow('https_only', 'Solo HTTPS (experimental)', 'Convierte automáticamente las direcciones http:// en https:// al navegar, salvo localhost e IPs locales. Un sitio que solo funcione con HTTP dejará de cargar mientras esté activo.')}
        <div class="stat-strip">
          <div class="stat"><b>${formatNum(state.stats?.blockedToday || 0)}</b><span>Bloqueados hoy</span></div>
          <div class="stat"><b>${formatNum(state.stats?.blockedTotal || 0)}</b><span>Bloqueados en total</span></div>
          <div class="stat"><b>${formatNum(state.shield?.blocklistSize || 0)}</b><span>Dominios en la lista local</span></div>
        </div>
        <div class="actions-row">
          <button class="btn danger" type="button" data-action="clear-browsing-data">${icon('trash')} Borrar datos de navegación</button>
          <button class="btn ghost danger" type="button" data-action="clear-history-settings">${icon('clock')} Borrar historial</button>
          <button class="btn ghost" type="button" data-action="reset-settings">${icon('refresh')} Restablecer ajustes</button>
        </div>
      </section>

      <section class="setting-card">
        <h3>Inicio y nueva pestaña</h3>
        <p>Decide qué ves al abrir una pestaña nueva y qué recuerda Vela entre sesiones.</p>
        ${toggleRow('restore_session', 'Restaurar pestañas al abrir', 'Vela recuerda las pestañas que tenías abiertas y las devuelve en el próximo inicio.')}
        ${toggleRow('show_top_sites', 'Accesos directos', 'Muestra tus favoritos y sitios frecuentes como tarjetas en la nueva pestaña.')}
        ${toggleRow('show_newtab_stats', 'Contadores de bloqueo', 'Muestra cuántos anuncios y rastreadores se bloquearon hoy y en total.')}
      </section>

      <section class="setting-card wide" id="settings-background">
        <h3>Fondo de la nueva pestaña</h3>
        <p>Fondos animados hechos con CSS y canvas (sin descargar nada de internet) o tu propia imagen local. Elige el que más te guste y ajusta su intensidad.</p>
        ${bgChoicesHtml()}
        <div class="bg-controls">
          ${toggleRow('newtab_bg_animated', 'Animar el fondo', 'Movimiento suave en aurora, olas, partículas, estrellas y rejilla. Si lo desactivas (o desactivas las animaciones de interfaz), el fondo queda estático.')}
          <div class="range-row">
            <div class="range-copy"><b>Velo de lectura</b><span>Oscurece un poco el fondo para que el buscador y el texto se lean mejor.</span></div>
            <input type="range" min="0" max="80" step="5" value="${Math.max(0, Math.min(80, Number(s.newtab_bg_dim) || 0))}" data-setting-range="newtab_bg_dim" aria-label="Intensidad del velo de lectura">
            <span class="range-val">${Math.max(0, Math.min(80, Number(s.newtab_bg_dim) || 0))}%</span>
          </div>
        </div>
        <div class="actions-row">
          <button class="btn" type="button" data-action="choose-newtab-bg">${icon('sparkles')} ${state.hasCustomBg ? 'Cambiar imagen…' : 'Elegir imagen…'}</button>
          <button class="btn ghost" type="button" data-action="remove-newtab-bg" ${state.hasCustomBg ? '' : 'disabled'}>${icon('trash')} Quitar imagen</button>
          <span class="mini-note">PNG, JPG, WebP, GIF o BMP · máx. 16 MB. La imagen se copia a tu perfil; no se sube a ningún sitio.</span>
        </div>
        ${state.private ? '<p class="mini-note">En una ventana privada los cambios de fondo no se guardan al cerrar.</p>' : ''}
      </section>

      <section class="setting-card wide" id="settings-tabs">
        <h3>Pestañas y navegación</h3>
        <p>Atajos y comportamiento de las pestañas, al estilo de Edge o Chrome.</p>
        ${toggleRow('alt_tab_tabs', 'Alt+Tab cambia entre pestañas de Vela (experimental)', 'Con el ajuste activo y más de una pestaña abierta, Alt+Tab (y Alt+Mayús+Tab) recorre las pestañas de Vela mientras la ventana está en primer plano y muestra un selector visual, en lugar de cambiar de aplicación. Desactívalo si prefieres el Alt+Tab normal de Windows.')}
        ${toggleRow('new_tab_after_current', 'Abrir pestañas nuevas junto a la actual', 'La pestaña nueva se coloca justo a la derecha de la activa en lugar del final de la tira. Ctrl+clic y clic central también lo respetan.')}
        <p class="hint"><kbd>Ctrl</kbd>+<kbd>Tab</kbd> y <kbd>Ctrl</kbd>+<kbd>Mayús</kbd>+<kbd>Tab</kbd> muestran el selector de pestañas y las recorren en orden; suelta Ctrl para abrir la resaltada. <kbd>F11</kbd> activa la pantalla completa de Vela y un vídeo en pantalla completa ocupa todo el monitor.</p>
      </section>

      <section class="setting-card">
        <h3>Descargas</h3>
        <p>Elige dónde guardar los archivos. Vela los escribe directamente ahí, sin servicios intermedios.</p>
        <div class="field-label">Carpeta actual</div>
        <div class="path-box">${icon('folder')}<span title="${esc(effDir)}">${esc(effDir)}</span></div>
        <div class="actions-row">
          <button class="btn" type="button" data-action="choose-download-dir">${icon('folder')} Cambiar carpeta…</button>
          <button class="btn ghost" type="button" data-action="reset-download-dir" ${s.download_dir ? '' : 'disabled'}>Usar la predeterminada</button>
        </div>
        <p class="mini-note">Los archivos ya descargados no se mueven al cambiar la carpeta.</p>
      </section>

      <section class="setting-card">
        <h3>Perfiles</h3>
        <p>Separa contextos con historial, favoritos, cookies, ajustes y sesión propios.</p>
        <div class="profile-hero ${profileColorClass(prof.color)}" style="margin-bottom:12px">
          <div class="profile-avatar sm">${esc(prof.emoji || '✦')}</div>
          <div class="profile-hero-copy"><b>${esc(prof.name)}</b><span>Perfil activo · ${state.profiles.length} perfil${state.profiles.length === 1 ? '' : 'es'} en este equipo</span></div>
        </div>
        <div class="actions-row" style="margin-top:0">
          <button class="btn primary" type="button" data-action="open-panel" data-panel="profiles">${icon('users')} Gestionar perfiles</button>
          <button class="btn ghost" type="button" data-action="open-panel" data-panel="profiles" data-create="1">${icon('plus')} Nuevo perfil</button>
        </div>
      </section>

      <section class="setting-card">
        <h3>Importar datos</h3>
        <p>Trae tus favoritos e historial de Chrome, Edge, Brave, Firefox, Vivaldi, Opera o de un archivo HTML exportado.</p>
        <div class="about-points" style="margin-top:0">
          <li>${icon('check')}<span>Lectura local y solo lectura: tu navegador anterior no se modifica.</span></li>
          <li>${icon('check')}<span>Los favoritos y páginas que ya tengas no se duplican.</span></li>
        </div>
        <div class="actions-row">
          <button class="btn primary" type="button" data-action="open-panel" data-panel="import">${icon('download')} Importar de otro navegador</button>
        </div>
      </section>

      ${updaterCardHtml()}

      <section class="setting-card wide">
        <div class="about-card">
          <div class="about-mark">${icon('flame')}</div>
          <div class="about-copy">
            <h3>Vela ${esc(state.version || '')}</h3>
            <p>Un navegador que se aparta del camino. Shell nativo en Rust, motor WebView2 y una interfaz hecha a medida. Sin anuncios, sin rastreadores, sin telemetría y sin cuentas.</p>
            <div class="tech-chips">
              <span class="chip">Rust</span><span class="chip">WebView2</span><span class="chip">Cero telemetría</span><span class="chip">MIT</span><span class="chip">${formatNum(state.shield?.blocklistSize || 0)} dominios</span>
            </div>
          </div>
        </div>
        <div class="actions-row">
          <button class="btn" type="button" data-action="open-external" data-url="${REPO_URL}">${icon('external')} Abrir en GitHub</button>
          <button class="btn ghost" type="button" data-action="open-panel" data-panel="shortcuts">${icon('keyboard')} Atajos de teclado</button>
          <button class="btn ghost" type="button" data-action="open-panel" data-panel="about">${icon('info')} Acerca de Vela</button>
        </div>
      </section>
    </div>`;
    return panelShell({
      kicker: 'Ajustes',
      title: 'Hazlo tuyo.',
      desc: 'Cada preferencia se guarda en tu equipo. Sin cuentas, sin sincronización forzada y sin valores que viajen a ningún servidor.',
      body
    });
  }

  // ---- Escudo ---------------------------------------------------------------
  function shieldPanelHtml() {
    const sh = state.shield || {};
    const host = sh.siteHost || '';
    const globalOn = !!sh.enabled;
    const siteException = !!sh.siteException;
    const off = !globalOn || siteException;
    const blockedPage = Number(sh.blockedOnPage || 0);
    const statusText = !globalOn
      ? 'El escudo global está desactivado. Actívalo para bloquear anuncios y rastreadores.'
      : !host
        ? 'Abre una página para ver la protección concreta de ese sitio.'
        : siteException
          ? 'Escudo desactivado solo para este sitio. Los anuncios y rastreadores pueden cargar aquí.'
          : blockedPage > 0
            ? `Vela bloqueó ${formatNum(blockedPage)} recurso${blockedPage === 1 ? '' : 's'} en esta página antes de que cargaran.`
            : 'Protección activa. En esta página todavía no se ha bloqueado nada.';
    const domains = Array.isArray(sh.domains) ? sh.domains : [];
    const domainsHtml = domains.length
      ? `<div class="blocked-list">${domains.map((d) => `<div class="blocked-row"><span>${esc(d.domain)}</span><span>${formatNum(d.count)} ${d.count === 1 ? 'bloqueo' : 'bloqueos'}</span></div>`).join('')}</div>`
      : `<p class="hint">${host ? 'Sin bloqueos en esta página por ahora.' : 'Los dominios bloqueados en la página activa aparecerán aquí.'}</p>`;

    const body = `
      <div class="shield-site-card">
        <div class="shield-orb ${off ? 'off' : ''}">${icon(off ? 'shield-off' : 'shield')}</div>
        <div class="shield-site-copy">
          <div class="host">${esc(host || 'Sin sitio activo')}</div>
          <p>${esc(statusText)}</p>
        </div>
        ${host ? `<button class="switch ${siteException ? '' : 'on'}" type="button" role="switch" aria-checked="${!siteException}" aria-label="Protección en este sitio" data-action="toggle-site-shield"><span class="switch-thumb"></span></button>` : ''}
      </div>

      <div class="shield-stats">
        <div class="shield-stat"><b>${formatNum(blockedPage)}</b><span>En esta página</span></div>
        <div class="shield-stat"><b>${formatNum(state.stats?.blockedToday || 0)}</b><span>Hoy</span></div>
        <div class="shield-stat"><b>${formatNum(state.stats?.blockedTotal || 0)}</b><span>Total acumulado</span></div>
        <div class="shield-stat"><b>${formatNum(sh.blocklistSize || 0)}</b><span>Dominios en la lista</span></div>
      </div>

      ${toggleRow('shield_enabled', 'Escudo de Vela', 'Filtro de red que bloquea anuncios, rastreadores y dominios maliciosos antes de que se descarguen.')}
      ${toggleRow('strict_tracking', 'Prevención de rastreo estricta', 'Protección nativa de WebView2 contra rastreadores entre sitios. Añade una segunda capa al escudo local.')}

      <div class="field-label" style="margin-top:18px">Bloqueados en esta página</div>
      ${domainsHtml}

      <div class="privacy-note">${icon('info')}<div><b>Todo ocurre en tu equipo.</b> La lista de dominios viaja dentro de Vela y nunca se descarga desde internet. No hay telemetría, ni cuentas, ni servidores nuestros que sepan qué visitas. Si una página se rompe, desactiva el escudo solo para ese sitio.</div></div>
      <div class="actions-row">
        <button class="btn" type="button" data-action="open-panel" data-panel="settings" data-section="privacy">${icon('settings')} Ajustes de privacidad</button>
        <button class="btn ghost" type="button" data-action="new-private">${icon('eye-off')} Abrir ventana privada</button>
      </div>`;
    return panelShell({
      kicker: 'Privacidad',
      title: 'Escudo de Vela',
      desc: 'Anuncios y rastreadores bloqueados antes de que carguen. Tú decides dónde bajar la guardia; por defecto, nunca.',
      body
    });
  }

  // ---- Menú -----------------------------------------------------------------
  function menuPanelHtml() {
    const active = activeTab();
    const prof = activeProfile();
    const canRead = !!(active && (active.canReader || active.reader) && !isNewtab(active));
    const canFind = !!(active && !isNewtab(active));
    const item = (action, iconName, label, shortcut = '', extra = '') =>
      `<button class="menu-item ${extra}" type="button" data-action="${action}">${icon(iconName)}<span class="menu-label">${esc(label)}</span>${shortcut ? `<span class="menu-shortcut">${esc(shortcut)}</span>` : ''}</button>`;
    const pitem = (iconName, label, panel, shortcut = '') =>
      `<button class="menu-item" type="button" data-action="open-panel" data-panel="${panel}">${icon(iconName)}<span class="menu-label">${esc(label)}</span>${shortcut ? `<span class="menu-shortcut">${esc(shortcut)}</span>` : ''}</button>`;
    return `<div class="menu-shell">
      <div class="menu-head">
        <div class="menu-brand">${icon('flame')}<span>vela</span><small>v${esc(state.version || '')}</small></div>
        <button class="icon-btn sm" type="button" data-action="close-overlay" title="Cerrar (Esc)" aria-label="Cerrar menú">${icon('x')}</button>
      </div>
      ${state.private ? '' : `<button class="profile-hero ${profileColorClass(prof.color)}" style="width:100%;text-align:left;margin:0 0 8px;padding:10px 12px" type="button" data-action="open-panel" data-panel="profiles" title="Cambiar o gestionar perfiles">
        <div class="profile-avatar sm">${esc(prof.emoji || '✦')}</div>
        <div class="profile-hero-copy"><b>${esc(prof.name)}</b><span>Perfil activo · cambiar o gestionar</span></div>
        ${icon('chevron-right')}
      </button>`}
      ${item('new-tab', 'plus', 'Nueva pestaña', 'Ctrl T')}
      ${state.private ? '' : item('new-private', 'eye-off', 'Nueva ventana privada', 'Ctrl ⇧ N')}
      <div class="menu-sep"></div>
      ${pitem('clock', 'Historial', 'history', 'Ctrl H')}
      ${pitem('bookmark', 'Favoritos', 'bookmarks', 'Ctrl B')}
      ${pitem('download', 'Descargas', 'downloads', 'Ctrl J')}
      <div class="menu-sep"></div>
      ${item('menu-find', 'search', 'Buscar en la página', 'Ctrl F', canFind ? '' : 'disabled')}
      ${item('menu-toggle-reader', 'reader', active && active.reader ? 'Salir del modo lectura' : 'Modo lectura', '', canRead ? '' : 'disabled')}
      ${pitem('shield', 'Escudo de Vela', 'shield')}
      <div class="menu-sep"></div>
      ${state.update && (state.update.status === 'available' || state.update.status === 'ready') ? `<button class="menu-item update-menu-item" type="button" data-action="${state.update.status === 'ready' ? 'apply-update' : 'open-panel'}" data-panel="settings" data-section="updates"><span class="update-menu-dot" aria-hidden="true"></span>${icon('download')}<span class="menu-label">${state.update.status === 'ready' ? `Reiniciar e instalar Vela ${esc(state.update.latestVersion)}` : `Actualización ${esc(state.update.latestVersion)} disponible`}</span><span class="menu-shortcut">${state.update.status === 'ready' ? 'Lista' : 'Nueva'}</span></button><div class="menu-sep"></div>` : ''}
      ${state.private ? '' : pitem('users', 'Perfiles', 'profiles')}
      ${state.private ? '' : pitem('download', 'Importar datos de otro navegador', 'import')}
      ${pitem('settings', 'Ajustes', 'settings', 'Ctrl ,')}
      ${pitem('keyboard', 'Atajos de teclado', 'shortcuts')}
      ${pitem('info', 'Acerca de Vela', 'about')}
      <div class="menu-sep"></div>
      ${item('menu-quit', 'power', 'Salir de Vela', '', 'danger')}
    </div>`;
  }

  // ---- Atajos ---------------------------------------------------------------
  function shortcutsPanelHtml() {
    const groups = [
      {
        title: 'Navegación', rows: [
          [['Ctrl', 'L'], 'Enfocar la barra de direcciones'],
          [['F6'], 'Enfocar la barra de direcciones'],
          [['Ctrl', 'K'], 'Abrir la paleta de comandos'],
          [['Ctrl', 'F'], 'Buscar en la página'],
          [['F3'], 'Siguiente coincidencia'],
          [['Alt', '←'], 'Atrás'],
          [['Alt', '→'], 'Adelante'],
          [['Ctrl', 'R'], 'Recargar la página'],
          [['Ctrl', 'P'], 'Imprimir']
        ]
      },
      {
        title: 'Pestañas', rows: [
          [['Ctrl', 'T'], 'Nueva pestaña'],
          [['Ctrl', 'W'], 'Cerrar pestaña'],
          [['Ctrl', '⇧', 'T'], 'Recuperar pestaña cerrada'],
          [['Ctrl', 'Tab'], 'Selector de pestañas (siguiente)'],
          [['Ctrl', '⇧', 'Tab'], 'Selector de pestañas (anterior)'],
          [['Alt', 'Tab'], 'Cambiar de pestaña (opcional, en Ajustes)'],
          [['Ctrl', '1…9'], 'Ir a la pestaña 1–9'],
          [['Clic', 'central'], 'Abrir enlace en pestaña nueva'],
          [['Ctrl', 'Clic'], 'Abrir enlace en segundo plano']
        ]
      },
      {
        title: 'Privacidad y herramientas', wide: true, rows: [
          [['Ctrl', 'D'], 'Añadir o quitar de favoritos'],
          [['Ctrl', 'H'], 'Abrir historial'],
          [['Ctrl', 'J'], 'Abrir descargas'],
          [['Ctrl', 'B'], 'Abrir favoritos'],
          [['Ctrl', ','], 'Abrir ajustes'],
          [['Ctrl', '⇧', 'N'], 'Nueva ventana privada'],
          [['Ctrl', '+'], 'Aumentar zoom'],
          [['Ctrl', '−'], 'Reducir zoom'],
          [['Ctrl', '0'], 'Restablecer zoom'],
          [['Ctrl', '⇧', 'Supr'], 'Borrar datos de navegación'],
          [['F11'], 'Pantalla completa de Vela (oculta la interfaz)'],
          [['Esc'], 'Salir de pantalla completa, cerrar paneles, búsqueda o modo lectura']
        ]
      }
    ];
    const body = `<div class="shortcut-groups">${groups.map((g) => `<section class="shortcut-card ${g.wide ? 'wide' : ''}"><h3>${esc(g.title)}</h3>${g.rows.map(([keys, label]) => `<div class="shortcut-row"><span>${esc(label)}</span>${keysHtml(keys)}</div>`).join('')}</section>`).join('')}</div>`;
    return panelShell({
      kicker: 'Productividad',
      title: 'Atajos de teclado',
      desc: 'Todo Vela a un par de teclas. Los atajos funcionan tanto en la interfaz como mientras navegas por una página.',
      body
    });
  }

  // ---- Acerca de ------------------------------------------------------------
  function aboutPanelHtml() {
    const body = `
      <div class="about-card">
        <div class="about-mark">${icon('flame')}</div>
        <div class="about-copy">
          <h3>Vela ${esc(state.version || '')}</h3>
          <p>Un navegador minimalista y privado para Windows. Navega ligero, sin anuncios, sin rastreadores y sin que tus datos salgan de tu equipo.</p>
          <div class="tech-chips">
            <span class="chip">Rust nativo</span><span class="chip">WebView2</span><span class="chip">Cero telemetría</span><span class="chip">Código abierto MIT</span>
          </div>
        </div>
      </div>
      <ul class="about-points">
        <li>${icon('check')}<span><b>Escudo local:</b> ${formatNum(state.shield?.blocklistSize || 0)} dominios de anuncios, rastreadores y malware viajan dentro del ejecutable. Nada se descarga en tiempo de ejecución.</span></li>
        <li>${icon('check')}<span><b>Privacidad real:</b> historial, favoritos, ajustes y sesión viven en <code>%LOCALAPPDATA%\\Vela</code>. Sin cuentas, sin sincronización, sin servidores propios.</span></li>
        <li>${icon('check')}<span><b>Pestañas de verdad:</b> cada pestaña conserva su página, su historial y su reproducción. Las pestañas en segundo plano se crean solo cuando las necesitas.</span></li>
        <li>${icon('check')}<span><b>Hecho a mano:</b> shell nativo en Rust, WebView2 para renderizar la web, interfaz propia en HTML/CSS/JS sin frameworks ni rastreadores de terceros.</span></li>
      </ul>
      <div class="actions-row">
        <button class="btn primary" type="button" data-action="open-external" data-url="${REPO_URL}">${icon('external')} Ver código en GitHub</button>
        <button class="btn ghost" type="button" data-action="open-panel" data-panel="shortcuts">${icon('keyboard')} Atajos de teclado</button>
        <button class="btn ghost" type="button" data-action="open-panel" data-panel="settings">${icon('settings')} Ajustes</button>
      </div>`;
    return panelShell({
      kicker: 'Acerca de',
      title: 'Vela',
      desc: 'Luz, no ruido. Un navegador que se aparta del camino.',
      body
    });
  }

  // ---- Perfiles -------------------------------------------------------------
  function emojiPickerHtml(selected, action) {
    return PROFILE_EMOJIS.map((emoji) => `<button type="button" class="emoji-option ${emoji === selected ? 'active' : ''}" data-action="${action}" data-emoji="${esc(emoji)}" aria-label="Icono ${esc(emoji)}" aria-pressed="${emoji === selected}">${emoji}</button>`).join('');
  }

  function colorPickerHtml(selected, action) {
    return PROFILE_COLORS.map((color) => `<button type="button" class="color-swatch ${profileColorClass(color)} ${color === selected ? 'active' : ''}" data-action="${action}" data-color="${color}" title="${esc(color)}" aria-label="Color ${esc(color)}" aria-pressed="${color === selected}">${icon('check')}</button>`).join('');
  }

  function profilesPanelHtml() {
    const profiles = state.profiles || [];
    const current = activeProfile();
    const editing = ui.editingProfile ? profiles.find((p) => p.id === ui.editingProfile) : null;
    const cards = profiles.map((p) => {
      const isActive = p.id === state.activeProfileId;
      return `<div class="profile-card ${profileColorClass(p.color)} ${isActive ? 'active' : ''}" data-profile-card="${esc(p.id)}">
        <div class="profile-avatar sm">${esc(p.emoji || '✦')}</div>
        <div class="profile-card-copy">
          <b>${esc(p.name)} ${isActive ? '<span class="profile-badge">Activo</span>' : ''}</b>
          <span>${isActive ? 'Historial, favoritos, cookies y ajustes propios' : 'Perfil aislado en este equipo'}</span>
        </div>
        <div class="profile-card-actions">
          ${isActive ? '' : `<button class="btn" type="button" data-action="switch-profile" data-id="${esc(p.id)}">Usar</button>`}
          <button class="icon-btn sm" type="button" data-action="edit-profile" data-id="${esc(p.id)}" title="Editar perfil" aria-label="Editar perfil ${esc(p.name)}">${icon('settings')}</button>
          ${!isActive && profiles.length > 1 ? `<button class="icon-btn sm row-del" type="button" data-action="delete-profile" data-id="${esc(p.id)}" title="Eliminar perfil" aria-label="Eliminar perfil ${esc(p.name)}">${icon('trash')}</button>` : ''}
        </div>
      </div>`;
    }).join('');

    const editHtml = editing ? `<div class="profile-edit ${profileColorClass(ui.editColor)}" id="editProfileForm">
        <h3>Editar «${esc(editing.name)}»</h3>
        <p>El nombre, el icono y el color son solo la cara visible; cada perfil mantiene sus datos separados.</p>
        <div class="profile-form-row">
          <label class="field">${icon('users')}<input id="editProfileName" type="text" maxlength="36" value="${esc(editing.name)}" placeholder="Nombre del perfil" aria-label="Nombre del perfil"></label>
          <button class="btn primary" type="button" data-action="save-profile" data-id="${esc(editing.id)}">${icon('check')} Guardar</button>
          <button class="btn ghost" type="button" data-action="cancel-edit-profile">Cancelar</button>
        </div>
        <div class="field-label">Icono</div>
        <div class="emoji-picker">${emojiPickerHtml(ui.editEmoji || editing.emoji, 'pick-edit-emoji')}</div>
        <div class="field-label">Color</div>
        <div class="color-picker">${colorPickerHtml(ui.editColor || editing.color, 'pick-edit-color')}</div>
      </div>` : '';

    const body = `
      <div class="profile-hero ${profileColorClass(current.color)}">
        <div class="profile-avatar lg">${esc(current.emoji || '✦')}</div>
        <div class="profile-hero-copy">
          <b>${esc(current.name)}</b>
          <span>Perfil activo · ${profiles.length} perfil${profiles.length === 1 ? '' : 'es'} en este equipo. Cada uno guarda su propio historial, favoritos, cookies, ajustes, descargas y sesión.</span>
        </div>
        <span class="profile-badge">En uso</span>
      </div>

      <div class="profiles-grid">${cards}</div>
      ${editHtml}

      <div class="profile-create ${profileColorClass(ui.newColor)}" id="newProfileForm">
        <h3>Crear un perfil nuevo</h3>
        <p>Se abrirá en una ventana nueva con su propio espacio aislado. El perfil actual permanece intacto y podrás volver a él cuando quieras.</p>
        <div class="profile-form-row">
          <label class="field">${icon('users')}<input id="newProfileName" type="text" maxlength="36" placeholder="Nombre del perfil (ej. Trabajo, Personal, Estudios)" aria-label="Nombre del perfil nuevo"></label>
          <button class="btn primary" type="button" data-action="create-profile">${icon('plus')} Crear y abrir</button>
        </div>
        <div class="field-label">Icono</div>
        <div class="emoji-picker">${emojiPickerHtml(ui.newEmoji || '🚀', 'pick-new-emoji')}</div>
        <div class="field-label">Color</div>
        <div class="color-picker">${colorPickerHtml(ui.newColor || 'sky', 'pick-new-color')}</div>
      </div>
      <div class="privacy-note">${icon('info')}<div><b>¿Cómo funcionan?</b> Cada perfil usa una carpeta y un perfil de WebView2 distintos dentro de <code>%LOCALAPPDATA%\\Vela\\profiles</code>. Al cambiar de perfil, Vela abre una ventana nueva con ese perfil y cierra la actual. Las ventanas privadas no usan perfiles.</div></div>`;
    return panelShell({
      kicker: 'Perfiles',
      title: 'Tus espacios.',
      desc: 'Trabajo, estudios, personal o lo que tú quieras: historial, favoritos, cookies, ajustes, descargas y sesión separados de verdad.',
      body
    });
  }

  // ---- Importar -------------------------------------------------------------
  function importPanelHtml() {
    const sources = ui.importSources;
    let listHtml = '';
    if (sources === null) {
      listHtml = `<div class="import-empty">Buscando navegadores instalados y sus perfiles…</div>`;
    } else if (!sources.length) {
      listHtml = `<div class="import-empty">No se encontraron navegadores con favoritos o historial en este equipo. Puedes importar un archivo HTML exportado desde tu navegador.</div>`;
    } else {
      listHtml = `<div class="import-list">${sources.map((s) => {
        const done = ui.importDone && ui.importDone[s.id];
        return `<div class="import-card ${done ? 'done' : ''}">
          <div class="import-logo">${esc(BROWSER_LETTER[s.browser] || (s.browser_name || '?').charAt(0))}</div>
          <div class="import-copy">
            <b>${esc(s.browser_name)} · ${esc(s.profile)}</b>
            <span>${formatNum(s.bookmarks)} favorito${s.bookmarks === 1 ? '' : 's'} · ${formatNum(s.history)} página${s.history === 1 ? '' : 's'} de historial disponibles</span>
          </div>
          <button class="btn" type="button" data-action="import-source" data-id="${esc(s.id)}" ${done ? 'disabled' : ''}>${done ? `${icon('check')} Importado` : 'Importar'}</button>
        </div>`;
      }).join('')}</div>`;
    }
    const body = `
      <div class="import-section-title">Navegadores detectados en este equipo</div>
      ${listHtml}
      <div class="import-section-title">Desde un archivo</div>
      <div class="import-card">
        <div class="import-logo">H</div>
        <div class="import-copy">
          <b>Archivo HTML de favoritos</b>
          <span>Chrome, Edge, Firefox, Brave, Vivaldi, Opera y Safari permiten exportar tus favoritos como HTML.</span>
        </div>
        <button class="btn" type="button" data-action="choose-import-file">Elegir archivo…</button>
      </div>
      <div class="privacy-note">${icon('info')}<div><b>Solo lectura y en tu equipo.</b> Vela lee una copia temporal de las bases de datos de historial y de los favoritos; nunca modifica el navegador de origen ni envía nada a internet. Se importan favoritos e historial, no contraseñas, extensiones ni cookies.</div></div>
      <div class="actions-row">
        <button class="btn ghost" type="button" data-action="reload-import-sources">${icon('refresh')} Volver a detectar</button>
        <button class="btn ghost" type="button" data-action="open-panel" data-panel="settings">${icon('settings')} Volver a ajustes</button>
      </div>`;
    return panelShell({
      kicker: 'Migración',
      title: 'Importar datos',
      desc: 'Trae tus favoritos e historial desde otros navegadores. Los duplicados se omiten y todo queda disponible al instante en Vela.',
      body
    });
  }

  // ---- Paleta de comandos ---------------------------------------------------
  function renderCommandsPanel(opts = {}) {
    els.panel.innerHTML = `<div class="cmd-shell">
      <div class="cmd-top">
        ${icon('command')}
        <input id="cmdInput" type="text" autocomplete="off" spellcheck="false" placeholder="Escribe un comando, pestaña, favorito o búsqueda…" aria-label="Paleta de comandos">
        <kbd>Esc</kbd>
      </div>
      <div id="cmdResults" class="cmd-results"></div>
      <div class="cmd-foot">
        <div class="legend">
          <span><kbd>↑</kbd><kbd>↓</kbd> navegar</span>
          <span><kbd>↵</kbd> abrir</span>
          <span><kbd>Esc</kbd> cerrar</span>
        </div>
        <span>Vela · comandos y navegación</span>
      </div>
    </div>`;
    const input = $('#cmdInput');
    if (input) {
      input.value = ui.cmdQuery;
      if (opts.focus) {
        requestAnimationFrame(() => {
          if (ui.overlay !== 'commands') return;
          input.focus();
          input.setSelectionRange(input.value.length, input.value.length);
        });
      }
    }
    renderCommandResults();
  }

  function actionItems() {
    const active = activeTab();
    const hasPage = !!(active && active.url);
    const bm = !!(active && isBookmarked(active.url));
    const canRead = !!(active && (active.canReader || active.reader) && hasPage);
    return [
      { id: 'new-tab', title: 'Nueva pestaña', subtitle: 'Abrir una pestaña en blanco', icon: 'plus', hint: 'Ctrl T', keywords: 'nueva tab abrir', run: () => ipc({ cmd: 'new_tab' }) },
      { id: 'private', title: 'Nueva ventana privada', subtitle: 'Sesión aislada que no guarda historial', icon: 'eye-off', hint: 'Ctrl ⇧ N', keywords: 'privada incognito incognita', run: () => ipc({ cmd: 'open_private' }) },
      { id: 'reopen', title: 'Recuperar pestaña cerrada', subtitle: 'Volver a abrir la última pestaña que cerraste', icon: 'clock', hint: 'Ctrl ⇧ T', keywords: 'reabrir deshacer', disabled: !state.canReopen, run: () => ipc({ cmd: 'shortcut', action: 'reopen_tab' }) },
      { id: 'find', title: 'Buscar en la página', subtitle: 'Encontrar texto dentro de la página actual', icon: 'search', hint: 'Ctrl F', keywords: 'buscar encontrar texto', disabled: !hasPage, run: () => ipc({ cmd: 'shortcut', action: 'find' }) },
      { id: 'bookmark', title: bm ? 'Quitar de favoritos' : 'Añadir a favoritos', subtitle: bm ? 'Quitar la página actual de tus favoritos' : 'Guardar la página actual en favoritos', icon: 'star', hint: 'Ctrl D', keywords: 'favorito guardar bookmark', disabled: !hasPage, run: () => ipc({ cmd: 'toggle_bookmark' }) },
      { id: 'reader', title: active && active.reader ? 'Salir del modo lectura' : 'Activar modo lectura', subtitle: 'Leer el artículo sin anuncios ni distracciones', icon: 'reader', keywords: 'lectura articulo limpiar', disabled: !canRead, run: () => ipc({ cmd: 'toggle_reader' }) },
      { id: 'history', title: 'Abrir historial', subtitle: 'Buscar y gestionar las páginas que visitaste', icon: 'clock', hint: 'Ctrl H', keywords: 'historial pasado', keep: true, run: () => openOverlay('history') },
      { id: 'bookmarks', title: 'Abrir favoritos', subtitle: 'Ver y organizar tus sitios guardados', icon: 'bookmark', hint: 'Ctrl B', keywords: 'favoritos guardados', keep: true, run: () => openOverlay('bookmarks') },
      { id: 'downloads', title: 'Abrir descargas', subtitle: 'Ver archivos descargados y su estado', icon: 'download', hint: 'Ctrl J', keywords: 'descargas archivos', keep: true, run: () => openOverlay('downloads') },
      { id: 'shield', title: 'Escudo de Vela', subtitle: 'Ver anuncios y rastreadores bloqueados', icon: 'shield', keywords: 'escudo privacidad bloqueos anuncios rastreadores', keep: true, run: () => openOverlay('shield') },
      { id: 'profiles', title: 'Gestionar perfiles', subtitle: 'Crear, editar o cambiar de perfil aislado', icon: 'users', keywords: 'perfiles perfil cuentas espacios trabajo personal', disabled: !!state.private, keep: true, run: () => openOverlay('profiles') },
      { id: 'import', title: 'Importar datos de otro navegador', subtitle: 'Favoritos e historial de Chrome, Edge, Brave, Firefox…', icon: 'download', keywords: 'importar migrar favoritos historial chrome edge brave firefox opera vivaldi', disabled: !!state.private, keep: true, run: () => openOverlay('import') },
      { id: 'download-dir', title: 'Cambiar carpeta de descargas', subtitle: 'Elegir otra carpeta para los próximos archivos', icon: 'folder', keywords: 'descargas carpeta directorio guardar', run: () => ipc({ cmd: 'choose_download_dir' }) },
      { id: 'settings', title: 'Abrir ajustes', subtitle: 'Tema, acento, búsqueda, privacidad y sesión', icon: 'settings', hint: 'Ctrl ,', keywords: 'ajustes configuracion preferencias tema', keep: true, run: () => openOverlay('settings') },
      { id: 'shortcuts', title: 'Ver atajos de teclado', subtitle: 'Todos los atajos de Vela en una tabla', icon: 'keyboard', keywords: 'atajos teclado shortcuts', keep: true, run: () => openOverlay('shortcuts') },
      { id: 'about', title: 'Acerca de Vela', subtitle: 'Versión, filosofía y enlaces del proyecto', icon: 'info', keywords: 'acerca info version', keep: true, run: () => openOverlay('about') },
      { id: 'clear', title: 'Borrar datos de navegación', subtitle: 'Cookies, caché y almacenamiento local', icon: 'trash', keywords: 'borrar limpiar cookies cache datos privacidad', run: () => confirmClearData() },
      { id: 'github', title: 'Abrir Vela en GitHub', subtitle: 'Código fuente, issues y novedades', icon: 'external', keywords: 'github codigo fuente repo', run: () => ipc({ cmd: 'open_external', url: REPO_URL }) },
      { id: 'quit', title: 'Salir de Vela', subtitle: 'Cerrar el navegador', icon: 'power', keywords: 'salir cerrar quit', run: () => ipc({ cmd: 'quit' }) }
    ];
  }

  function getCommandItems(rawQuery) {
    const q = String(rawQuery || '').trim();
    const items = [];
    const seen = new Set();
    const webItem = q ? webActionItem(q) : null;

    let actions = actionItems().filter((a) => !a.disabled);
    let scoredActions = [];
    if (q) {
      scoredActions = actions.map((a) => {
        const score = Math.max(
          fuzzyScore(a.title, q),
          fuzzyScore(a.keywords || '', q) * 0.72,
          fuzzyScore(a.subtitle || '', q) * 0.3
        );
        return { a, score };
      }).filter((x) => x.score > 0).sort((x, y) => y.score - x.score);
      actions = scoredActions.map((x) => x.a);
    }

    // Si lo escrito coincide claramente con un comando, los comandos van primero.
    // Si parece una URL, un bang o una búsqueda, la acción web va primero.
    let actionsFirst = false;
    if (q && scoredActions.length) {
      const top = scoredActions[0].a;
      const ql = q.toLowerCase();
      const title = top.title.toLowerCase();
      const tokens = ql.split(/\s+/).filter(Boolean);
      const hay = `${title} ${(top.keywords || '').toLowerCase()}`;
      const strong = title === ql || title.startsWith(ql) || tokens.every((t) => hay.includes(t));
      actionsFirst = strong && !looksLikeUrl(q) && !q.startsWith('!');
    }

    const addActions = () => {
      for (const a of actions.slice(0, q ? 7 : 12)) {
        items.push({ kind: 'action', group: 'Acciones', title: a.title, subtitle: a.subtitle, icon: a.icon, hint: a.hint, run: a.run, keep: a.keep });
      }
    };
    const addWeb = () => {
      if (webItem) items.push(webItem);
    };

    if (actionsFirst) { addActions(); addWeb(); } else { addWeb(); addActions(); }

    if (q) {
      addMatching(items, seen, 'tab', 'Pestañas abiertas', 'Pestaña', state.tabs.filter((t) => t.id !== state.activeTabId && t.url), q, 3);
      addMatching(items, seen, 'bookmark', 'Favoritos', 'Favorito', [...(state.bookmarks || [])].reverse(), q, 2);
      addMatching(items, seen, 'history', 'Historial', 'Historial', state.history || [], q, 4);
      addMatching(items, seen, 'site', 'Sitios frecuentes', 'Sitio', state.topSites || [], q, 2);
    } else {
      addMatching(items, seen, 'tab', 'Pestañas abiertas', 'Pestaña', state.tabs.filter((t) => t.id !== state.activeTabId && t.url), '', 4);
    }
    return items.slice(0, 16);
  }

  function renderCommandResults() {
    const host = $('#cmdResults');
    if (!host) return;
    ui.cmdItems = getCommandItems(ui.cmdQuery);
    if (ui.cmdIndex >= ui.cmdItems.length) ui.cmdIndex = Math.max(0, ui.cmdItems.length - 1);
    host.innerHTML = renderSuggestItems(ui.cmdItems, ui.cmdIndex, { indexAttr: 'data-cmd-index', empty: 'Sin resultados. Prueba con otras palabras.' });
    hydrateFavicons(host);
  }

  function runCommandItem(item, event) {
    if (!item || item.disabled) return;
    if (item.kind === 'action') {
      if (item.keep) {
        if (typeof item.run === 'function') item.run();
      } else {
        closeOverlay();
        if (typeof item.run === 'function') item.run();
      }
      return;
    }
    runSuggestion(item, event);
  }

  // ---------------------------------------------------------------------------
  // Confirmaciones
  // ---------------------------------------------------------------------------
  function confirmDialog({ title, message, confirmLabel = 'Confirmar', cancelLabel = 'Cancelar', danger = true, onConfirm }) {
    ui.confirm = { onConfirm };
    els.modalRoot.innerHTML = `<div class="modal-backdrop" data-modal-backdrop>
      <div class="modal" role="alertdialog" aria-modal="true" aria-labelledby="modalTitle" aria-describedby="modalDesc">
        <div class="modal-icon">${icon(danger ? 'alert' : 'info')}</div>
        <h3 id="modalTitle">${esc(title)}</h3>
        <p id="modalDesc">${esc(message)}</p>
        <div class="modal-actions">
          <button class="btn ghost" type="button" data-modal-action="cancel">${esc(cancelLabel)}</button>
          <button class="btn ${danger ? 'danger' : 'primary'}" type="button" data-modal-action="confirm">${esc(confirmLabel)}</button>
        </div>
      </div>
    </div>`;
    requestAnimationFrame(() => {
      const btn = els.modalRoot.querySelector('[data-modal-action="cancel"]');
      if (btn) btn.focus();
    });
  }

  function closeConfirm() {
    ui.confirm = null;
    els.modalRoot.innerHTML = '';
  }

  function acceptConfirm() {
    const current = ui.confirm;
    closeConfirm();
    if (current && typeof current.onConfirm === 'function') current.onConfirm();
  }

  function confirmClearData() {
    confirmDialog({
      title: '¿Borrar datos de navegación?',
      message: 'Se eliminarán cookies, caché, almacenamiento local y sesiones iniciadas de este perfil. Tu historial, favoritos y ajustes no se tocan. Esta acción no se puede deshacer.',
      confirmLabel: 'Borrar datos',
      onConfirm: () => ipc({ cmd: 'clear_browsing_data' })
    });
  }

  function confirmClearHistory() {
    confirmDialog({
      title: '¿Borrar todo el historial?',
      message: 'Se eliminarán todas las páginas visitadas guardadas en este equipo. Tus favoritos y ajustes no se tocan.',
      confirmLabel: 'Borrar historial',
      onConfirm: () => ipc({ cmd: 'clear_history' })
    });
  }

  function confirmClearDownloads() {
    confirmDialog({
      title: '¿Limpiar la lista de descargas?',
      message: 'Solo se vacía la lista de Vela. Los archivos descargados permanecen intactos en tu carpeta de Descargas.',
      confirmLabel: 'Limpiar lista',
      onConfirm: () => ipc({ cmd: 'clear_downloads' })
    });
  }

  // ---------------------------------------------------------------------------
  // Toasts
  // ---------------------------------------------------------------------------
  function showToast(message, tone = 'info') {
    if (!message) return;
    const icons = { success: 'check', error: 'alert', warn: 'alert', info: 'info' };
    const el = document.createElement('div');
    el.className = `toast ${tone}`;
    el.innerHTML = `${icon(icons[tone] || 'info')}<span>${esc(message)}</span>`;
    els.toasts.appendChild(el);
    while (els.toasts.children.length > 3) els.toasts.removeChild(els.toasts.firstChild);
    setTimeout(() => {
      el.classList.add('out');
      setTimeout(() => { if (el.parentNode) el.parentNode.removeChild(el); }, 240);
    }, 3200);
  }

  // ---------------------------------------------------------------------------
  // Nueva pestaña: dropdown
  // ---------------------------------------------------------------------------
  function closeNewtabDrop() {
    els.ntDrop.hidden = true;
    els.ntDrop.innerHTML = '';
    ui.ntItems = [];
    ui.ntIndex = 0;
  }

  function renderNewtabDrop() {
    const q = els.newtabInput.value.trim();
    if (!q) { closeNewtabDrop(); return; }
    const items = buildSuggestions(q);
    if (!ui.ntDrop.hidden && q === ui.ntQuery) {
      // misma consulta: conservar selección si sigue siendo válida
      ui.ntItems = items;
      if (ui.ntIndex >= ui.ntItems.length) ui.ntIndex = 0;
    } else {
      ui.ntQuery = q;
      ui.ntItems = items;
      ui.ntIndex = 0;
    }
    els.ntDrop.innerHTML = renderSuggestItems(ui.ntItems, ui.ntIndex, { empty: 'Sin sugerencias.' });
    els.ntDrop.hidden = false;
    hydrateFavicons(els.ntDrop);
  }

  // ---------------------------------------------------------------------------
  // Acciones de paneles
  // ---------------------------------------------------------------------------
  function updateSetting(key, value) {
    if (key === 'theme' || key === 'accent') {
      state.settings[key] = value;
      applyTheme();
    }
    ipc({ cmd: 'update_settings', patch: { [key]: value } });
  }

  function handlePanelAction(actionEl, event) {
    const action = actionEl.dataset.action;
    const active = activeTab();
    switch (action) {
      case 'close-overlay': closeOverlay(); break;
      case 'open-panel': openOverlay(actionEl.dataset.panel, { section: actionEl.dataset.section || null, create: actionEl.dataset.create === '1' }); break;
      case 'open-url': {
        const url = actionEl.dataset.url || '';
        if (!url) break;
        if (event && (event.ctrlKey || event.metaKey)) ipc({ cmd: 'new_tab', url, activate: false });
        else navigateText(url);
        break;
      }
      case 'delete-history':
        if (actionEl.dataset.id) ipc({ cmd: 'delete_history', id: actionEl.dataset.id });
        break;
      case 'clear-history': confirmClearHistory(); break;
      case 'add-bookmark-current':
        if (active && active.url) ipc({ cmd: 'add_bookmark', url: active.url, title: active.title || hostOf(active.url) });
        break;
      case 'delete-bookmark':
        if (actionEl.dataset.id) ipc({ cmd: 'remove_bookmark', id: actionEl.dataset.id });
        break;
      case 'clear-downloads': confirmClearDownloads(); break;
      case 'open-downloads-folder': ipc({ cmd: 'open_downloads_folder' }); break;
      case 'open-download':
        if (actionEl.dataset.id) ipc({ cmd: 'open_download', id: actionEl.dataset.id });
        break;
      case 'toggle-setting':
        if (actionEl.dataset.key) updateSetting(actionEl.dataset.key, !state.settings[actionEl.dataset.key]);
        break;
      case 'set-setting':
        if (actionEl.dataset.key) updateSetting(actionEl.dataset.key, actionEl.dataset.value);
        break;
      case 'clear-browsing-data': confirmClearData(); break;
      case 'clear-history-settings': confirmClearHistory(); break;
      case 'choose-bg-option': {
        const bg = actionEl.dataset.bg || 'default';
        if (bg === 'image' && !state.hasCustomBg) { ipc({ cmd: 'choose_newtab_bg' }); break; }
        updateSetting('newtab_bg', bg);
        break;
      }
      case 'choose-newtab-bg': ipc({ cmd: 'choose_newtab_bg' }); break;
      case 'remove-newtab-bg': ipc({ cmd: 'remove_newtab_bg' }); break;
      case 'set-default-browser': ipc({ cmd: 'open_default_apps' }); break;
      case 'export-bookmarks': ipc({ cmd: 'export_bookmarks' }); break;
      case 'export-backup': ipc({ cmd: 'export_backup' }); break;
      case 'toggle-site-shield': ipc({ cmd: 'toggle_site_shield', host: (state.shield && state.shield.siteHost) || '' }); break;
      case 'open-external':
        if (actionEl.dataset.url) ipc({ cmd: 'open_external', url: actionEl.dataset.url });
        break;
      case 'new-private': closeOverlay(); ipc({ cmd: 'open_private' }); break;
      case 'new-tab': closeOverlay(); ipc({ cmd: 'new_tab' }); break;
      case 'menu-find': closeOverlay(); ipc({ cmd: 'shortcut', action: 'find' }); break;
      case 'menu-toggle-reader': closeOverlay(); ipc({ cmd: 'toggle_reader' }); break;
      case 'menu-quit': ipc({ cmd: 'quit' }); break;

      // Perfiles
      case 'switch-profile':
        if (actionEl.dataset.id) ipc({ cmd: 'switch_profile', id: actionEl.dataset.id });
        break;
      case 'edit-profile': {
        const id = actionEl.dataset.id;
        const prof = (state.profiles || []).find((p) => p.id === id);
        if (!prof) break;
        ui.editingProfile = id;
        ui.editEmoji = prof.emoji || '✦';
        ui.editColor = prof.color || 'amber';
        renderPanel('profiles', { focus: false });
        requestAnimationFrame(() => {
          const input = $('#editProfileName');
          if (input) { input.focus(); input.select(); }
          const form = $('#editProfileForm');
          if (form && typeof form.scrollIntoView === 'function') form.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
        });
        break;
      }
      case 'cancel-edit-profile':
        ui.editingProfile = null;
        renderPanel('profiles', { focus: false });
        break;
      case 'pick-edit-emoji':
        if (ui.editingProfile) {
          ui.editEmoji = actionEl.dataset.emoji || '✦';
          $$('#editProfileForm .emoji-option').forEach((b) => { const on = b.dataset.emoji === ui.editEmoji; b.classList.toggle('active', on); b.setAttribute('aria-pressed', on ? 'true' : 'false'); });
        }
        break;
      case 'pick-edit-color':
        if (ui.editingProfile) {
          ui.editColor = actionEl.dataset.color || 'amber';
          $$('#editProfileForm .color-swatch').forEach((b) => { const on = b.dataset.color === ui.editColor; b.classList.toggle('active', on); b.setAttribute('aria-pressed', on ? 'true' : 'false'); });
          const form = $('#editProfileForm');
          if (form) form.className = `profile-edit ${profileColorClass(ui.editColor)}`;
        }
        break;
      case 'pick-new-emoji':
        ui.newEmoji = actionEl.dataset.emoji || '🚀';
        $$('#newProfileForm .emoji-option').forEach((b) => { const on = b.dataset.emoji === ui.newEmoji; b.classList.toggle('active', on); b.setAttribute('aria-pressed', on ? 'true' : 'false'); });
        break;
      case 'pick-new-color':
        ui.newColor = actionEl.dataset.color || 'sky';
        $$('#newProfileForm .color-swatch').forEach((b) => { const on = b.dataset.color === ui.newColor; b.classList.toggle('active', on); b.setAttribute('aria-pressed', on ? 'true' : 'false'); });
        {
          const form = $('#newProfileForm');
          if (form) form.className = `profile-create ${profileColorClass(ui.newColor)}`;
        }
        break;
      case 'create-profile': {
        const input = $('#newProfileName');
        const name = (input && input.value || '').trim();
        if (!name) { if (input) { input.focus(); input.classList.add('invalid'); } showToast('Escribe un nombre para el perfil nuevo.', 'warn'); break; }
        ipc({ cmd: 'create_profile', name, emoji: ui.newEmoji || '🚀', color: ui.newColor || 'sky' });
        break;
      }
      case 'save-profile': {
        const id = actionEl.dataset.id || ui.editingProfile;
        const input = $('#editProfileName');
        const name = (input && input.value || '').trim();
        if (!id) break;
        if (!name) { if (input) input.focus(); showToast('El perfil necesita un nombre.', 'warn'); break; }
        ipc({ cmd: 'update_profile', id, name, emoji: ui.editEmoji || '✦', color: ui.editColor || 'amber' });
        ui.editingProfile = null;
        break;
      }
      case 'delete-profile': {
        const id = actionEl.dataset.id;
        const prof = (state.profiles || []).find((p) => p.id === id);
        if (!id || !prof) break;
        confirmDialog({
          title: `¿Eliminar el perfil «${prof.name}»?`,
          message: 'Se borrarán de forma permanente su historial, favoritos, ajustes, descargas y cookies guardadas en este equipo. Esta acción no se puede deshacer.',
          confirmLabel: 'Eliminar perfil',
          onConfirm: () => ipc({ cmd: 'delete_profile', id })
        });
        break;
      }

      // Importación
      case 'import-source':
        if (actionEl.dataset.id && !actionEl.disabled) {
          actionEl.disabled = true;
          actionEl.textContent = 'Importando…';
          ipc({ cmd: 'import_source', id: actionEl.dataset.id });
        }
        break;
      case 'choose-import-file':
        ipc({ cmd: 'choose_import_file' });
        break;
      case 'reload-import-sources':
        ui.importSources = null;
        ui.importDone = {};
        renderPanel('import', { focus: false });
        ipc({ cmd: 'get_import_sources' });
        break;

      // Descargas y ajustes
      case 'check-updates': ipc({ cmd: 'check_updates' }); break;
      case 'download-update': ipc({ cmd: 'download_update' }); break;
      case 'apply-update': ipc({ cmd: 'apply_update' }); break;
      case 'choose-download-dir': ipc({ cmd: 'choose_download_dir' }); break;
      case 'reset-download-dir': ipc({ cmd: 'reset_download_dir' }); break;
      case 'reset-settings':
        confirmDialog({
          title: '¿Restablecer todos los ajustes?',
          message: 'Tema, búsqueda, privacidad, nueva pestaña, descargas y sugerencias volverán a sus valores de fábrica. Tus favoritos, historial y perfiles no se tocan.',
          confirmLabel: 'Restablecer ajustes',
          onConfirm: () => ipc({ cmd: 'reset_settings' })
        });
        break;
      default: break;
    }
  }

  // ---------------------------------------------------------------------------
  // Teclado en la interfaz (cuando el foco está en el chrome o en nueva pestaña)
  // ---------------------------------------------------------------------------
  function isLetter(e, letter) {
    const key = (e.key || '').toLowerCase();
    const code = e.code || '';
    return key === letter || code === 'Key' + letter.toUpperCase();
  }

  function focusUrlBar() {
    if (ui.overlay === 'omnibox') {
      els.urlInput.focus();
      els.urlInput.select();
      return;
    }
    openOverlay('omnibox', { select: true });
  }

  function onGlobalKeydown(e) {
    if (ui.confirm) {
      if (e.key === 'Escape') { e.preventDefault(); closeConfirm(); }
      return;
    }
    if (e.defaultPrevented) return;

    const ctrl = e.ctrlKey || e.metaKey;
    const key = (e.key || '').toLowerCase();
    const code = e.code || '';

    if (key === 'escape') {
      if (ui.overlay) { e.preventDefault(); closeOverlay(); return; }
      if (state.switcherOpen) { e.preventDefault(); ipc({ cmd: 'switcher_hide' }); return; }
      if (!els.ntDrop.hidden) { e.preventDefault(); closeNewtabDrop(); return; }
      if (state.findOpen) { e.preventDefault(); closeFind(); return; }
      return;
    }

    if (ctrl && !e.altKey && !e.shiftKey) {
      let handled = true;
      if (isLetter(e, 't')) ipc({ cmd: 'shortcut', action: 'new_tab' });
      else if (isLetter(e, 'w')) ipc({ cmd: 'shortcut', action: 'close_tab' });
      else if (isLetter(e, 'l')) focusUrlBar();
      else if (isLetter(e, 'k')) openOverlay('commands');
      else if (isLetter(e, 'f')) ipc({ cmd: 'shortcut', action: 'find' });
      else if (isLetter(e, 'h')) openOverlay('history');
      else if (isLetter(e, 'j')) openOverlay('downloads');
      else if (isLetter(e, 'd')) ipc({ cmd: 'shortcut', action: 'toggle_bookmark' });
      else if (isLetter(e, 'b')) openOverlay('bookmarks');
      else if (isLetter(e, 'r')) ipc({ cmd: 'shortcut', action: 'reload' });
      else if (isLetter(e, 'p')) ipc({ cmd: 'shortcut', action: 'print' });
      else if (key === ',' || code === 'Comma') openOverlay('settings');
      else if (key === '+' || key === '=' || code === 'NumpadAdd') ipc({ cmd: 'shortcut', action: 'zoom_in' });
      else if (key === '-' || key === '_' || code === 'NumpadSubtract') ipc({ cmd: 'shortcut', action: 'zoom_out' });
      else if (key === '0' || code === 'Numpad0') ipc({ cmd: 'shortcut', action: 'zoom_reset' });
      else if (key === 'tab') ipc({ cmd: 'shortcut', action: 'next_tab' });
      else if (/^[1-9]$/.test(key) || /^Digit[1-9]$/.test(code)) ipc({ cmd: 'shortcut', action: 'tab_' + (/^[1-9]$/.test(key) ? key : code.slice(5)) });
      else handled = false;
      if (handled) { e.preventDefault(); e.stopPropagation(); }
      return;
    }

    if (ctrl && e.shiftKey && !e.altKey) {
      let handled = true;
      if (isLetter(e, 't')) ipc({ cmd: 'shortcut', action: 'reopen_tab' });
      else if (isLetter(e, 'n')) ipc({ cmd: 'shortcut', action: 'private_window' });
      else if (isLetter(e, 'p') || isLetter(e, 'k')) openOverlay('commands');
      else if (key === 'tab') ipc({ cmd: 'shortcut', action: 'prev_tab' });
      else if (key === 'delete' || key === 'backspace') openOverlay('settings', { section: 'privacy' });
      else if (isLetter(e, 'r')) ipc({ cmd: 'shortcut', action: 'reload' });
      else handled = false;
      if (handled) { e.preventDefault(); e.stopPropagation(); }
      return;
    }

    if (e.altKey && !ctrl && !e.shiftKey) {
      if (key === 'arrowleft') { e.preventDefault(); ipc({ cmd: 'shortcut', action: 'back' }); }
      else if (key === 'arrowright') { e.preventDefault(); ipc({ cmd: 'shortcut', action: 'forward' }); }
      return;
    }

    if (!ctrl && !e.altKey) {
      if (key === 'f5') { e.preventDefault(); ipc({ cmd: 'shortcut', action: 'reload' }); }
      else if (key === 'f6') { e.preventDefault(); focusUrlBar(); }
      else if (key === 'f3') { e.preventDefault(); ipc({ cmd: 'shortcut', action: 'find_next' }); }
      else if (key === 'f11') { e.preventDefault(); ipc({ cmd: 'shortcut', action: 'toggle_fullscreen' }); }
    }
  }

  // ---------------------------------------------------------------------------
  // Eventos de la interfaz
  // ---------------------------------------------------------------------------
  // Barra de favoritos
  if (els.bookmarksBar) {
    els.bookmarksBar.addEventListener('click', (e) => {
      const btn = e.target.closest('[data-bm-url]');
      if (!btn) return;
      const url = btn.dataset.bmUrl || '';
      if (!url) return;
      if (e.ctrlKey || e.metaKey) ipc({ cmd: 'new_tab', url, activate: false });
      else if (e.shiftKey) ipc({ cmd: 'new_tab', url, activate: true });
      else ipc({ cmd: 'navigate', text: url });
    });
    els.bookmarksBar.addEventListener('auxclick', (e) => {
      if (e.button !== 1) return;
      const btn = e.target.closest('[data-bm-url]');
      if (!btn || !btn.dataset.bmUrl) return;
      e.preventDefault();
      ipc({ cmd: 'new_tab', url: btn.dataset.bmUrl, activate: false });
    });
  }

  // Pestañas
  els.tabs.addEventListener('click', (e) => {
    const closeBtn = e.target.closest('[data-close-tab]');
    if (closeBtn) {
      e.stopPropagation();
      ipc({ cmd: 'close_tab', id: Number(closeBtn.dataset.closeTab) });
      return;
    }
    const tab = e.target.closest('.tab');
    if (tab) ipc({ cmd: 'activate_tab', id: Number(tab.dataset.tabId) });
  });
  els.tabs.addEventListener('auxclick', (e) => {
    if (e.button !== 1) return;
    const tab = e.target.closest('.tab');
    if (tab) { e.preventDefault(); ipc({ cmd: 'close_tab', id: Number(tab.dataset.tabId) }); }
  });
  els.tabs.addEventListener('dragstart', (e) => {
    const tab = e.target.closest('.tab');
    if (!tab) return;
    ui.dragTabId = Number(tab.dataset.tabId);
    tab.classList.add('dragging');
    try {
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', String(ui.dragTabId));
    } catch (_) { /* nada */ }
  });
  els.tabs.addEventListener('dragover', (e) => {
    if (ui.dragTabId == null) return;
    const tab = e.target.closest('.tab');
    if (!tab) return;
    e.preventDefault();
    const id = Number(tab.dataset.tabId);
    if (id === ui.dragTabId) return;
    const rect = tab.getBoundingClientRect();
    const before = e.clientX < rect.left + rect.width / 2;
    $$('.tab', els.tabs).forEach((t) => t.classList.remove('drop-before', 'drop-after'));
    tab.classList.add(before ? 'drop-before' : 'drop-after');
    ui.dropTargetId = id;
    ui.dropBefore = before;
    try { e.dataTransfer.dropEffect = 'move'; } catch (_) { /* nada */ }
  });
  els.tabs.addEventListener('drop', (e) => {
    if (ui.dragTabId == null || ui.dropTargetId == null) return;
    e.preventDefault();
    const dragged = ui.dragTabId;
    const target = ui.dropTargetId;
    const before = ui.dropBefore;
    if (dragged !== target) {
      const ids = state.tabs.map((t) => t.id).filter((id) => id !== dragged);
      let idx = ids.indexOf(target);
      if (idx >= 0) {
        if (!before) idx += 1;
        ids.splice(idx, 0, dragged);
        ipc({ cmd: 'reorder_tabs', ids });
      }
    }
    ui.dragTabId = null;
    ui.dropTargetId = null;
  });
  els.tabs.addEventListener('dragend', () => {
    ui.dragTabId = null;
    ui.dropTargetId = null;
    $$('.tab', els.tabs).forEach((t) => t.classList.remove('dragging', 'drop-before', 'drop-after'));
  });

  // Toolbar
  els.newTabBtn.addEventListener('click', () => ipc({ cmd: 'new_tab' }));
  els.backBtn.addEventListener('click', () => ipc({ cmd: 'back' }));
  els.forwardBtn.addEventListener('click', () => ipc({ cmd: 'forward' }));
  els.reloadBtn.addEventListener('click', () => {
    const active = activeTab();
    ipc({ cmd: active && active.loading ? 'stop' : 'reload' });
  });
  els.bookmarkBtn.addEventListener('click', () => ipc({ cmd: 'toggle_bookmark' }));
  els.readerBtn.addEventListener('click', () => ipc({ cmd: 'toggle_reader' }));
  els.shieldBtn.addEventListener('click', () => openOverlay('shield'));
  els.downloadsBtn.addEventListener('click', () => openOverlay('downloads'));
  els.bookmarksBtn.addEventListener('click', () => openOverlay('bookmarks'));
  els.profileBtn.addEventListener('click', () => openOverlay('profiles'));
  els.menuBtn.addEventListener('click', () => openOverlay('menu'));

  // Barra de direcciones (omnibox)
  els.urlInput.addEventListener('focus', () => {
    if (ui.overlay === 'omnibox') return;
    if (!ui.overlay) openOverlay('omnibox', { select: true });
  });
  els.urlInput.addEventListener('click', () => {
    if (ui.overlay !== 'omnibox') openOverlay('omnibox', { select: true });
  });
  els.urlInput.addEventListener('input', () => {
    if (ui.overlay !== 'omnibox') openOverlay('omnibox', { select: false });
    else renderOmniPanel(true);
  });
  els.urlInput.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (ui.overlay !== 'omnibox' || !ui.omniItems.length) return;
      e.preventDefault();
      e.stopPropagation();
      const dir = e.key === 'ArrowDown' ? 1 : -1;
      ui.omniIndex = (ui.omniIndex + dir + ui.omniItems.length) % ui.omniItems.length;
      updateSelected(els.omniPanel, 'data-suggest-index', ui.omniIndex);
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      const raw = els.urlInput.value.trim();
      if (e.ctrlKey || e.metaKey) {
        if (!raw) return;
        closeOverlayLocal();
        ipc({ cmd: 'new_tab', url: raw, activate: true });
        return;
      }
      const item = ui.omniItems[ui.omniIndex];
      if (item) runSuggestion(item, e);
      else if (raw) navigateText(raw);
      return;
    }
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (ui.overlay === 'omnibox') closeOverlay();
      else els.urlInput.blur();
      return;
    }
    if (e.key === 'Tab') {
      const item = ui.omniItems[ui.omniIndex];
      if (item && item.url) {
        e.preventDefault();
        e.stopPropagation();
        els.urlInput.value = item.url;
        ui.omniIndex = 0;
        renderOmniPanel(true);
      }
    }
  });

  // Nueva pestaña
  els.newtabInput.addEventListener('focus', () => { if (els.newtabInput.value.trim()) renderNewtabDrop(); });
  els.newtabInput.addEventListener('input', () => { ui.ntQuery = ''; renderNewtabDrop(); });
  els.newtabInput.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (els.ntDrop.hidden || !ui.ntItems.length) return;
      e.preventDefault();
      e.stopPropagation();
      const dir = e.key === 'ArrowDown' ? 1 : -1;
      ui.ntIndex = (ui.ntIndex + dir + ui.ntItems.length) % ui.ntItems.length;
      updateSelected(els.ntDrop, 'data-suggest-index', ui.ntIndex);
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      const raw = els.newtabInput.value.trim();
      if (e.ctrlKey || e.metaKey) {
        if (!raw) return;
        closeNewtabDrop();
        ipc({ cmd: 'new_tab', url: raw, activate: true });
        return;
      }
      const item = !els.ntDrop.hidden ? ui.ntItems[ui.ntIndex] : null;
      if (item) runSuggestion(item, e);
      else if (raw) navigateText(raw);
      return;
    }
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (!els.ntDrop.hidden) closeNewtabDrop();
      else { els.newtabInput.value = ''; els.newtabInput.blur(); }
      return;
    }
  });
  els.newtabGo.addEventListener('click', () => {
    const raw = els.newtabInput.value.trim();
    if (raw) navigateText(raw); else els.newtabInput.focus();
  });
  els.ntDrop.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-suggest-index]');
    if (!btn) return;
    const item = ui.ntItems[Number(btn.dataset.suggestIndex)];
    if (item) runSuggestion(item, e);
  });
  els.ntTiles.addEventListener('click', (e) => {
    const tile = e.target.closest('.tile');
    if (tile && tile.dataset.url) navigateText(tile.dataset.url);
  });
  els.ntPrivateBtn.addEventListener('click', () => ipc({ cmd: 'open_private' }));

  // Overlay: clic en el fondo
  els.overlay.addEventListener('click', (e) => {
    if (e.target === els.overlay) closeOverlay();
  });
  els.omniPanel.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-suggest-index]');
    if (!btn) return;
    const item = ui.omniItems[Number(btn.dataset.suggestIndex)];
    if (item) runSuggestion(item, e);
  });

  // Panel: clic, input, cambio y teclado
  els.panel.addEventListener('click', (e) => {
    const cmdBtn = e.target.closest('[data-cmd-index]');
    if (cmdBtn) {
      runCommandItem(ui.cmdItems[Number(cmdBtn.dataset.cmdIndex)], e);
      return;
    }
    const actionEl = e.target.closest('[data-action]');
    if (actionEl) handlePanelAction(actionEl, e);
  });
  els.panel.addEventListener('input', (e) => {
    const target = e.target;
    if (target.id === 'cmdInput') {
      ui.cmdQuery = target.value;
      ui.cmdIndex = 0;
      renderCommandResults();
    } else if (target.id === 'histSearch') {
      ui.histQuery = target.value;
      renderHistoryList();
    } else if (target.id === 'bmSearch') {
      ui.bmQuery = target.value;
      renderBookmarksList();
    } else if (target.matches && target.matches('input[data-setting-range]')) {
      // Vista previa en vivo del velo del fondo; se guarda al soltar.
      const key = target.dataset.settingRange;
      const val = Math.max(0, Math.min(80, Number(target.value) || 0));
      state.settings[key] = val;
      const row = target.closest('.range-row');
      const out = row && row.querySelector('.range-val');
      if (out) out.textContent = `${val}%`;
      renderNewtabBg();
    }
  });
  els.panel.addEventListener('change', (e) => {
    const target = e.target;
    if (target.matches && target.matches('select[data-setting-select]')) {
      updateSetting(target.dataset.settingSelect, target.value);
    } else if (target.matches && target.matches('input[data-setting-range]')) {
      updateSetting(target.dataset.settingRange, Math.max(0, Math.min(80, Number(target.value) || 0)));
    }
  });
  els.panel.addEventListener('keydown', (e) => {
    const target = e.target;
    if (target.id === 'cmdInput') {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        if (!ui.cmdItems.length) return;
        e.preventDefault();
        e.stopPropagation();
        const dir = e.key === 'ArrowDown' ? 1 : -1;
        ui.cmdIndex = (ui.cmdIndex + dir + ui.cmdItems.length) % ui.cmdItems.length;
        updateSelected($('#cmdResults'), 'data-cmd-index', ui.cmdIndex);
      } else if (e.key === 'Enter') {
        e.preventDefault();
        e.stopPropagation();
        const item = ui.cmdItems[ui.cmdIndex];
        if (item) runCommandItem(item, e);
        else if (ui.cmdQuery.trim()) navigateText(ui.cmdQuery);
      } else if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        closeOverlay();
      }
    } else if ((target.id === 'histSearch' || target.id === 'bmSearch') && e.key === 'Enter') {
      const first = target.id === 'histSearch' ? $('#histList .row-main') : $('#bmList .row-main');
      if (first) { e.preventDefault(); first.click(); }
    } else if (target.id === 'newProfileName' && e.key === 'Enter') {
      e.preventDefault();
      const btn = $('#newProfileForm [data-action="create-profile"]');
      if (btn) btn.click();
    } else if (target.id === 'editProfileName' && e.key === 'Enter') {
      e.preventDefault();
      const btn = $('#editProfileForm [data-action="save-profile"]');
      if (btn) btn.click();
    }
  });

  // Modal
  els.modalRoot.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-modal-action]');
    if (btn) {
      if (btn.dataset.modalAction === 'confirm') acceptConfirm();
      else closeConfirm();
      return;
    }
    if (e.target.matches && e.target.matches('[data-modal-backdrop]')) closeConfirm();
  });

  // Find bar
  els.findInput.addEventListener('input', scheduleFind);
  els.findInput.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      clearTimeout(ui.findTimer);
      sendFind(e.shiftKey);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeFind();
    }
  });
  els.findPrevBtn.addEventListener('click', () => sendFind(true));
  els.findNextBtn.addEventListener('click', () => sendFind(false));
  els.findCloseBtn.addEventListener('click', closeFind);

  // Clic fuera del dropdown de nueva pestaña
  document.addEventListener('click', (e) => {
    if (els.ntDrop.hidden) return;
    if (e.target.closest && e.target.closest('.hero-search')) return;
    closeNewtabDrop();
  });

  document.addEventListener('keydown', onGlobalKeydown);
  // Al soltar Ctrl o Alt se confirma la pestaña elegida en el selector.
  document.addEventListener('keyup', (e) => {
    if (state.switcherOpen && (e.key === 'Control' || e.key === 'Meta' || e.key === 'Alt')) {
      ipc({ cmd: 'switcher_hide' });
    }
  });
  els.switcher.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-switcher-tab]');
    if (!btn) return;
    ipc({ cmd: 'activate_tab', id: Number(btn.dataset.switcherTab) });
  });
  window.addEventListener('resize', () => {
    if (bgState.visible && bgState.canvas) {
      setupBgCanvas(bgState.mode);
      startBgLoop();
    }
  });

  // ---------------------------------------------------------------------------
  // API que invoca Rust
  // ---------------------------------------------------------------------------
  function focusNewtabIfNeeded() {
    const active = activeTab();
    if (ui.overlay) return;
    if (active && isNewtab(active)) {
      requestAnimationFrame(() => {
        if (ui.overlay) return;
        const current = activeTab();
        if (!current || !isNewtab(current)) return;
        const focused = document.activeElement;
        if (!focused || focused === document.body || focused === els.urlInput || focused.closest('#newtab')) {
          els.newtabInput.focus();
        }
      });
    }
  }

  function onInit(payload) {
    Object.assign(state, payload || {});
    state.settings = Object.assign({}, DEFAULT_SETTINGS, state.settings || {});
    state.update = Object.assign({}, DEFAULT_UPDATE, state.update || {});
    state.profiles = Array.isArray(state.profiles) ? state.profiles : [];
    state.profiles = state.profiles.length ? state.profiles : [{ id: 'default', name: 'Principal', color: 'amber', emoji: '✦' }];
    state.history = Array.isArray(payload && payload.history) ? payload.history : [];
    ui.ready = true;
    ui.lastActiveId = state.activeTabId;
    applyTheme();
    if (PANEL_MODE) {
      document.documentElement.dataset.panel = 'true';
      const p = payload && payload.panel;
      if (p && p.name && p.open !== false) {
        openOverlay(p.name, { section: p.section || null, create: !!p.create });
      } else {
        updateView();
      }
      return;
    }
    renderTabs();
    renderToolbar(true);
    renderBookmarksBar();
    renderNewtab();
    renderFindbar();
    renderSwitcher();
    renderOverlay({ focus: false });
    updateView();
    focusNewtabIfNeeded();
  }

  function onState(next) {
    if (!next) return;
    const prevActive = state.activeTabId;
    const prevOverlayOpen = state.overlayOpen;
    const prevFindOpen = state.findOpen;
    const history = state.history;
    Object.assign(state, next);
    state.settings = Object.assign({}, DEFAULT_SETTINGS, state.settings || {});
    state.update = Object.assign({}, DEFAULT_UPDATE, state.update || {});
    state.profiles = Array.isArray(state.profiles) ? state.profiles : [];
    state.history = history;
    applyTheme();

    if (PANEL_MODE) {
      if (ui.overlay && !state.overlayOpen) closeOverlayLocal();
      if (ui.overlay) {
        if (ui.overlay === 'commands') {
          // No re-renderizar para no perder lo escrito; se refresca al teclear.
        } else if (ui.overlay === 'omnibox') {
          renderOmniPanel(false);
        } else if (ui.overlay === 'bookmarks') {
          renderBookmarksList();
        } else if (ui.overlay === 'history') {
          // La lista se actualiza con onHistory.
        } else if (ui.overlay === 'import') {
          // La lista de fuentes se actualiza con onImportSources / onImportDone.
        } else {
          renderPanel(ui.overlay, { focus: false });
        }
        schedulePanelSize();
      }
      updateView();
      return;
    }

    const activeChanged = state.activeTabId !== prevActive;
    if (activeChanged) ui.lastActiveId = state.activeTabId;

    // Si Rust cerró el overlay (navegación, cambio de pestaña, find…), cerramos el local.
    if (ui.overlay) {
      const hold = Date.now() < (ui.overlayHoldUntil || 0);
      if (activeChanged || (!state.overlayOpen && !hold)) {
        closeOverlayLocal();
      }
    }
    if (state.overlayOpen) ui.overlayHoldUntil = 0;

    renderTabs();
    renderToolbar(activeChanged || !ui.overlay);
    renderBookmarksBar();
    renderNewtab();
    renderFindbar();
    renderSwitcher();

    if (activeChanged && !ui.overlay) {
      els.urlInput.value = activeTab()?.url || '';
      els.newtabInput.value = '';
      closeNewtabDrop();
    }

    if (state.findOpen && prevFindOpen !== true) {
      requestAnimationFrame(() => { if (state.findOpen) { els.findInput.focus(); els.findInput.select(); } });
    }

    if (ui.overlay) {
      if (ui.overlay === 'omnibox') {
        renderOmniPanel(false);
      } else if (ui.overlay === 'commands') {
        // No re-renderizar para no perder lo escrito; la paleta se refresca al teclear.
      } else if (ui.overlay === 'bookmarks') {
        renderBookmarksList();
      } else if (ui.overlay === 'history') {
        // La lista se actualiza con onHistory.
      } else if (ui.overlay === 'import') {
        // La lista de fuentes se actualiza con onImportSources / onImportDone.
      } else {
        renderPanel(ui.overlay, { focus: false });
      }
    }

    updateView();

    if ((activeChanged && activeTab() && isNewtab(activeTab())) || (prevOverlayOpen && !state.overlayOpen && !ui.overlay)) {
      focusNewtabIfNeeded();
    }
  }

  function onHistory(items) {
    state.history = Array.isArray(items) ? items : [];
    if (ui.overlay === 'history') renderHistoryList();
    else if (ui.overlay === 'omnibox') renderOmniPanel(false);
    if (PANEL_MODE) schedulePanelSize();
  }

  function onEvent(evt) {
    if (!evt) return;
    if (evt.type === 'toast') showToast(evt.message, evt.tone || 'info');
  }

  function onCommand(command, data) {
    if (command === 'focus_url') {
      openOverlay('omnibox', { select: true });
    } else if (command === 'open_panel' && data && data.panel) {
      openOverlay(data.panel, { section: data.section || null, create: !!data.create });
    } else if (command === 'focus_find') {
      // Si había un panel/omnibox local abierto, la búsqueda en página lo sustituye.
      if (ui.overlay) closeOverlayLocal();
      els.findbar.hidden = false;
      requestAnimationFrame(() => {
        els.findInput.focus();
        els.findInput.select();
      });
    }
  }

  function onFindResult(data) {
    if (!data) return;
    ui.findCount = Number(data.count) || 0;
    ui.findIndex = Number(data.index) || 0;
    ui.findApprox = !!data.approximate;
    updateFindCount();
  }

  function onImportSources(sources) {
    ui.importSources = Array.isArray(sources) ? sources : [];
    if (ui.overlay === 'import') renderPanel('import', { focus: false });
  }

  function onImportDone(info) {
    if (!info) return;
    ui.importDone = ui.importDone || {};
    ui.importDone[info.id || 'html'] = true;
    if (ui.overlay === 'import') renderPanel('import', { focus: false });
  }

  window.__vela = { onInit, onState, onHistory, onEvent, onCommand, onFindResult, onImportSources, onImportDone };

  // Arranque: pedimos el estado inicial a Rust.
  if (PANEL_MODE) {
    setInterval(() => { if (ui.overlay) schedulePanelSize(); }, 400);
    ipc({ cmd: 'panel_ready' });
  } else {
    ipc({ cmd: 'ready' });
  }
})();
