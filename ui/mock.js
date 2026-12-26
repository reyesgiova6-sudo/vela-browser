/* Mock de vista previa: simula a Rust para probar la interfaz en un navegador. */
(() => {
  const params = new URLSearchParams(location.search);
  const view = params.get('view') || 'newtab';
  const theme = params.get('theme') || 'dark';
  const accent = params.get('accent') || 'amber';
  const now = Math.floor(Date.now() / 1000);

  function fav(letter, bg, fg = '#ffffff') {
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="16" fill="${bg}"/><text x="32" y="44" font-family="Arial,sans-serif" font-size="36" font-weight="700" text-anchor="middle" fill="${fg}">${letter}</text></svg>`;
    return 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
  }

  const sites = {
    github: { url: 'https://github.com/reyesgiova6-sudo/vela-browser', title: 'reyesgiova6-sudo/vela-browser — GitHub', favicon: fav('G', '#1f2328', '#ffffff'), host: 'github.com' },
    rust: { url: 'https://www.rust-lang.org/', title: 'Rust Programming Language', favicon: fav('R', '#c7561f'), host: 'rust-lang.org' },
    wiki: { url: 'https://es.wikipedia.org/wiki/Navegador_web', title: 'Navegador web — Wikipedia, la enciclopedia libre', favicon: fav('W', '#3b3b3b'), host: 'es.wikipedia.org' },
    hn: { url: 'https://news.ycombinator.com/', title: 'Hacker News', favicon: fav('Y', '#ff6600'), host: 'news.ycombinator.com' },
    ddg: { url: 'https://duckduckgo.com/', title: 'DuckDuckGo — Privacy, simplified.', favicon: fav('D', '#de5833'), host: 'duckduckgo.com' },
    mdn: { url: 'https://developer.mozilla.org/es/docs/Web/API/WebView2', title: 'WebView2 — MDN Web Docs', favicon: fav('M', '#1b1b1b', '#fff'), host: 'developer.mozilla.org' },
    wry: { url: 'https://github.com/tauri-apps/wry', title: 'tauri-apps/wry: Cross-platform WebView library in Rust', favicon: fav('W', '#0f766e'), host: 'github.com' },
    vercel: { url: 'https://vercel.com/', title: 'Vercel: Build and deploy the best web experiences', favicon: fav('▲', '#000000'), host: 'vercel.com' }
  };

  const history = [
    { id: 'h1', ...sites.github, visited_at: now - 60, visit_count: 6 },
    { id: 'h2', ...sites.rust, visited_at: now - 600, visit_count: 4 },
    { id: 'h3', ...sites.wiki, visited_at: now - 1500, visit_count: 2 },
    { id: 'h4', ...sites.hn, visited_at: now - 2600, visit_count: 9 },
    { id: 'h5', ...sites.ddg, visited_at: now - 3600, visit_count: 3 },
    { id: 'h6', ...sites.mdn, visited_at: now - 5000, visit_count: 1 },
    { id: 'h7', ...sites.wry, visited_at: now - 86400 - 1200, visit_count: 5 },
    { id: 'h8', title: 'Lumen — navegador minimalista', url: 'https://lumen.example/', favicon: fav('L', '#6d28d9'), visited_at: now - 86400 - 5000, visit_count: 1 },
    { id: 'h9', title: 'The Rust Programming Language — libro en español', url: 'https://book.rust-lang.org/', favicon: fav('R', '#c7561f'), visited_at: now - 86400 * 2 - 3600, visit_count: 3 },
    { id: 'h10', title: 'Zen Browser — beautiful, fast and private', url: 'https://zen-browser.app/', favicon: fav('Z', '#e5484d'), visited_at: now - 86400 * 3 - 7000, visit_count: 2 },
    { id: 'h11', title: 'Servo — web rendering engine', url: 'https://servo.org/', favicon: fav('S', '#0ea5e9'), visited_at: now - 86400 * 5, visit_count: 1 },
    { id: 'h12', title: 'MDN Web Docs — CSS Custom Highlight API', url: 'https://developer.mozilla.org/es/docs/Web/API/CSS_Custom_Highlight_API', favicon: fav('M', '#1b1b1b'), visited_at: now - 86400 * 8, visit_count: 1 }
  ];

  const bookmarks = [
    { id: 'b1', ...sites.github, added_at: now - 3600 },
    { id: 'b2', ...sites.rust, added_at: now - 7200 },
    { id: 'b3', ...sites.mdn, added_at: now - 86400 },
    { id: 'b4', ...sites.wry, added_at: now - 86400 * 3 },
    { id: 'b5', ...sites.hn, added_at: now - 86400 * 6 }
  ];

  const topSites = [
    { ...sites.github, visits: 6 },
    { ...sites.rust, visits: 4 },
    { ...sites.hn, visits: 9 },
    { ...sites.wiki, visits: 2 },
    { ...sites.mdn, visits: 1 },
    { ...sites.ddg, visits: 3 }
  ].map(s => ({ url: s.url, title: s.title, favicon: s.favicon, host: s.host, visits: s.visits }));

  const downloads = [
    { id: 'd1', url: 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe', filename: 'rustup-init.exe', path: 'C:\\Users\\reyes\\Downloads\\rustup-init.exe', state: 'done', started_at: now - 900, finished_at: now - 880 },
    { id: 'd2', url: 'https://github.com/reyesgiova6-sudo/vela-browser/archive/refs/heads/main.zip', filename: 'vela-browser-main.zip', path: 'C:\\Users\\reyes\\Downloads\\vela-browser-main.zip', state: 'done', started_at: now - 500, finished_at: now - 480 },
    { id: 'd3', url: 'https://example.com/vela-wallpaper-4k.png', filename: 'vela-wallpaper-4k.png', path: 'C:\\Users\\reyes\\Downloads\\vela-wallpaper-4k.png', state: 'downloading', started_at: now - 8, finished_at: null }
  ];

  const isPage = !['newtab', 'private'].includes(view);
  const tabs = isPage ? [
    { id: 1, ...sites.github, loading: false, canGoBack: true, canGoForward: false, zoom: 1, reader: false, canReader: true, blocked: 4 },
    { id: 2, ...sites.wiki, loading: false, canGoBack: false, canGoForward: true, zoom: 1, reader: true, canReader: true, blocked: 0 },
    { id: 3, ...sites.rust, loading: false, canGoBack: true, canGoForward: true, zoom: 1, reader: false, canReader: true, blocked: 2 },
    { id: 4, ...sites.hn, loading: false, canGoBack: false, canGoForward: false, zoom: 1, reader: false, canReader: false, blocked: 0 }
  ] : [
    { id: 1, url: '', title: 'Nueva pestaña', favicon: null, loading: false, canGoBack: false, canGoForward: false, zoom: 1, reader: false, canReader: false, blocked: 0 }
  ];

  const state = {
    tabs,
    activeTabId: 1,
    settings: { theme, accent, search_engine: 'ddg', shield_enabled: true, strict_tracking: true, restore_session: true, send_dnt: true, https_only: false, show_top_sites: true, show_newtab_stats: true, newtab_style: params.get('newtab') || 'editorial', animations: true, suggest_tabs: true, suggest_bookmarks: true, suggest_history: true, suggest_sites: true, download_dir: '', shield_exceptions: [] },
    profiles: [
      { id: 'default', name: 'Principal', color: 'amber', emoji: '✦', created_at: now - 86400 * 30 },
      { id: 'trabajo', name: 'Trabajo', color: 'sky', emoji: '💼', created_at: now - 86400 * 12 },
      { id: 'estudios', name: 'Estudios', color: 'mint', emoji: '📚', created_at: now - 86400 * 4 }
    ],
    activeProfileId: 'default',
    canManageProfiles: true,
    downloadDirEffective: 'C:\\Users\\reyes\\Downloads',
    bookmarks,
    downloads,
    topSites,
    stats: { blockedTotal: 1284, blockedToday: 37, daily: {} },
    shield: { enabled: true, strict: true, blocklistSize: 91972, siteHost: isPage ? 'github.com' : '', siteException: false, blockedOnPage: isPage ? 4 : 0, domains: isPage ? [{ domain: 'google-analytics.com', count: 2 }, { domain: 'doubleclick.net', count: 1 }, { domain: 'facebook.net', count: 1 }] : [] },
    private: view === 'private',
    version: '0.1.0',
    full: !isPage,
    overlayOpen: false,
    findOpen: view === 'find',
    canReopen: true,
    historyCount: history.length,
    historyRev: 1,
    searchEngines: [
      { id: 'ddg', name: 'DuckDuckGo', home_url: 'https://duckduckgo.com/' },
      { id: 'brave', name: 'Brave Search', home_url: 'https://search.brave.com/' },
      { id: 'startpage', name: 'Startpage', home_url: 'https://www.startpage.com/' },
      { id: 'google', name: 'Google', home_url: 'https://www.google.com/' },
      { id: 'bing', name: 'Bing', home_url: 'https://www.bing.com/' },
      { id: 'youtube', name: 'YouTube', home_url: 'https://www.youtube.com/' },
      { id: 'wikipedia', name: 'Wikipedia (es)', home_url: 'https://es.wikipedia.org/' },
      { id: 'github', name: 'GitHub', home_url: 'https://github.com/' }
    ]
  };

  function pushState(extra = {}) {
    Object.assign(state, extra);
    window.__vela && window.__vela.onState(state);
  }

  window.ipc = {
    postMessage(raw) {
      let msg;
      try { msg = JSON.parse(raw); } catch (_) { return; }
      if (msg.cmd === 'ready') {
        window.__vela.onInit(Object.assign({}, state, { history }));
        setTimeout(() => {
          if (view === 'omnibox') {
            const inp = document.querySelector('#urlInput');
            window.__vela.onCommand('focus_url', {});
            inp.value = params.get('q') || 'rust';
            inp.dispatchEvent(new Event('input', { bubbles: true }));
          } else if (view === 'commands') {
            window.__vela.onCommand('open_panel', { panel: 'commands' });
            setTimeout(() => {
              const ci = document.querySelector('#cmdInput');
              if (ci && params.get('q')) { ci.value = params.get('q'); ci.dispatchEvent(new Event('input', { bubbles: true })); }
            }, 30);
          } else if (view === 'history') {
            window.__vela.onCommand('open_panel', { panel: 'history' });
          } else if (view === 'bookmarks') {
            window.__vela.onCommand('open_panel', { panel: 'bookmarks' });
          } else if (view === 'downloads') {
            window.__vela.onCommand('open_panel', { panel: 'downloads' });
          } else if (view === 'settings') {
            window.__vela.onCommand('open_panel', { panel: 'settings' });
          } else if (view === 'shield') {
            window.__vela.onCommand('open_panel', { panel: 'shield' });
          } else if (view === 'menu') {
            window.__vela.onCommand('open_panel', { panel: 'menu' });
          } else if (view === 'shortcuts') {
            window.__vela.onCommand('open_panel', { panel: 'shortcuts' });
          } else if (view === 'about') {
            window.__vela.onCommand('open_panel', { panel: 'about' });
          } else if (view === 'profiles') {
            window.__vela.onCommand('open_panel', { panel: 'profiles' });
          } else if (view === 'import') {
            window.__vela.onCommand('open_panel', { panel: 'import' });
          } else if (view === 'find') {
            window.__vela.onCommand('focus_find', {});
            setTimeout(() => {
              const fi = document.querySelector('#findInput');
              if (fi) { fi.value = 'wry'; fi.dispatchEvent(new Event('input', { bubbles: true })); }
              window.__vela.onFindResult({ count: 12, index: 3, approximate: false });
            }, 80);
          }
        }, 60);
        return;
      }
      if (msg.cmd === 'overlay') { pushState({ overlayOpen: !!msg.open, full: !!msg.open || !isPage || state.tabs.find(t => t.id === state.activeTabId)?.url === '' }); return; }
      if (msg.cmd === 'get_history') { window.__vela.onHistory(history); return; }
      if (msg.cmd === 'get_import_sources') {
        window.__vela.onImportSources([
          { id: 'chrome::Default', browser: 'chrome', browser_name: 'Google Chrome', profile: 'Principal', bookmarks: 48, history: 1263 },
          { id: 'edge::Default', browser: 'edge', browser_name: 'Microsoft Edge', profile: 'Principal', bookmarks: 17, history: 342 },
          { id: 'firefox::abc.default-release', browser: 'firefox', browser_name: 'Mozilla Firefox', profile: 'Principal', bookmarks: 9, history: 187 }
        ]);
        return;
      }
      if (msg.cmd === 'import_source') {
        const id = msg.id || 'html';
        setTimeout(() => {
          window.__vela.onImportDone({ id, bookmarks_added: 12, history_added: 120, skipped: 8, message: '12 favoritos y 120 páginas de historial importados (8 ya existían).' });
          window.__vela.onEvent({ type: 'toast', message: '12 favoritos y 120 páginas de historial importados (8 ya existían).', tone: 'success' });
        }, 500);
        return;
      }
      if (msg.cmd === 'get_profiles') { pushState(); return; }
      if (msg.cmd === 'update_settings') { Object.assign(state.settings, msg.patch || {}); pushState(); return; }
      if (msg.cmd === 'toggle_site_shield') { state.shield.siteException = !state.shield.siteException; pushState(); return; }
      if (msg.cmd === 'navigate') { console.log('mock navigate', msg.text); return; }
      if (msg.cmd === 'find_close') { pushState({ findOpen: false }); return; }
      if (msg.cmd === 'find') { window.__vela.onFindResult({ count: 12, index: 4, approximate: false }); return; }
      console.log('mock ipc', msg);
    }
  };
})();
