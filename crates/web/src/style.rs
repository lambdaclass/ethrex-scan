pub const STYLESHEET: &str = r#"
:root {
  --bg-canvas: #fafbfd;
  --bg-card: #ffffff;
  --bg-subtle: #f8f9fa;
  --bg-hover: #f3f5f8;
  --bg-hero-start: #111b36;
  --bg-hero-end: #182952;
  --border-color: #e9ecef;
  --border-strong: #dee2e6;
  --text-primary: #212529;
  --text-secondary: #6c757d;
  --text-muted: #8a94a6;
  --link-color: #0784c3;
  --link-hover: #066a9c;
  --shadow-card: 0 0.5rem 1.2rem rgba(189, 197, 209, 0.2);
  --shadow-menu: 0 0.5rem 1.5rem rgba(15, 23, 42, 0.14);
  --pill-success-bg: #e6f7f1;
  --pill-success-fg: #00a186;
  --pill-success-bd: #b8ebdc;
  --pill-fail-bg: #fdecef;
  --pill-fail-fg: #dc3545;
  --pill-fail-bd: #f5c2c7;
  --pill-out-bg: #fff4e5;
  --pill-out-fg: #b4690e;
  --pill-out-bd: #ffe0b2;
  --pill-neutral-bg: #f8f9fa;
  --pill-neutral-fg: #212529;
  --pill-neutral-bd: #dee2e6;
  --font-sans: -apple-system, BlinkMacSystemFont, "Roboto", "Inter", "Segoe UI", Helvetica, Arial, sans-serif;
  --font-mono: ui-monospace, "Roboto Mono", "JetBrains Mono", SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

[data-theme="dark"] {
  --bg-canvas: #111111;
  --bg-card: #151515;
  --bg-subtle: #1c1c1e;
  --bg-hover: #222226;
  --bg-hero-start: #0b1120;
  --bg-hero-end: #14203b;
  --border-color: #26262a;
  --border-strong: #323238;
  --text-primary: #f5f5f5;
  --text-secondary: #a1a1aa;
  --text-muted: #71717a;
  --link-color: #6ab5db;
  --link-hover: #8cc9e8;
  --shadow-card: 0 0.5rem 1.2rem rgba(0, 0, 0, 0.35);
  --shadow-menu: 0 0.5rem 1.5rem rgba(0, 0, 0, 0.55);
  --pill-success-bg: rgba(0, 161, 134, 0.16);
  --pill-success-fg: #34d399;
  --pill-success-bd: rgba(0, 161, 134, 0.35);
  --pill-fail-bg: rgba(220, 53, 69, 0.16);
  --pill-fail-fg: #f87171;
  --pill-fail-bd: rgba(220, 53, 69, 0.35);
  --pill-out-bg: rgba(245, 158, 11, 0.16);
  --pill-out-fg: #fbbf24;
  --pill-out-bd: rgba(245, 158, 11, 0.35);
  --pill-neutral-bg: #222226;
  --pill-neutral-fg: #e4e4e7;
  --pill-neutral-bd: #34343a;
}

* { box-sizing: border-box; }
html, body {
  margin: 0;
  padding: 0;
  background: var(--bg-canvas);
  color: var(--text-primary);
  font-family: var(--font-sans);
  font-size: 14px;
  line-height: 1.5;
  -webkit-font-smoothing: antialiased;
}
a { color: var(--link-color); text-decoration: none; }
a:hover { color: var(--link-hover); text-decoration: none; }
.mono { font-family: var(--font-mono); font-size: 0.835rem; }
.muted { color: var(--text-secondary); }
.small { font-size: 0.8125rem; }
.xsmall { font-size: 0.75rem; }

.container {
  max-width: 1400px;
  margin: 0 auto;
  padding: 0 16px;
}

/* Top Utility Bar (Exact Etherscan 40px slim bar) */
.topbar {
  background: var(--bg-card);
  border-bottom: 1px solid var(--border-color);
  height: 41px;
  display: flex;
  align-items: center;
  font-size: 0.8125rem;
}
.topbar-inner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  width: 100%;
}
.topbar-metrics {
  display: flex;
  align-items: center;
  gap: 16px;
  color: var(--text-secondary);
  white-space: nowrap;
}
.topbar-metrics .up { color: #00a186; font-weight: 500; }
.topbar-metrics .down { color: #dc3545; font-weight: 500; }
.topbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
.topbar-search {
  display: flex;
  align-items: center;
  background: var(--bg-subtle);
  border: 1px solid var(--border-strong);
  border-radius: 8px;
  padding: 2px 8px;
  width: 360px;
  max-width: 38vw;
}
.topbar-search:focus-within {
  border-color: var(--link-color);
  background: var(--bg-card);
}
.topbar-search input {
  border: none;
  background: transparent;
  color: var(--text-primary);
  font-size: 0.8125rem;
  width: 100%;
  outline: none;
  padding: 3px 6px;
}
.topbar-search .kbd {
  font-size: 0.7rem;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--bg-card);
  border: 1px solid var(--border-strong);
  color: var(--text-secondary);
}

/* Main Navbar with exact Etherscan dropdown menus */
.navbar {
  background: var(--bg-card);
  border-bottom: 1px solid var(--border-color);
  height: 54px;
  display: flex;
  align-items: center;
  position: relative;
  z-index: 40;
}
.navbar-inner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
}
.brand {
  display: flex;
  align-items: center;
  gap: 9px;
  font-weight: 700;
  font-size: 1.2rem;
  color: var(--text-primary);
  letter-spacing: -0.02em;
}
.brand-mark {
  width: 28px;
  height: 28px;
  border-radius: 50%;
  background: #21325b;
  color: #ffffff;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.nav-links {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 0.875rem;
}
.nav-item {
  position: relative;
}
.nav-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 14px 12px;
  color: var(--text-primary);
  font-weight: 400;
}
.nav-link:hover, .nav-link.active { color: var(--link-color); }
.dropdown-menu {
  display: none;
  position: absolute;
  top: 100%;
  left: 0;
  min-width: 230px;
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-top: 3px solid #0784c3;
  border-radius: 0 0 10px 10px;
  box-shadow: var(--shadow-menu);
  padding: 8px 6px;
  z-index: 50;
}
.nav-item:hover .dropdown-menu,
.nav-item:focus-within .dropdown-menu {
  display: block;
}
.dropdown-menu a {
  display: block;
  padding: 7px 12px;
  border-radius: 6px;
  color: var(--text-primary);
  font-size: 0.835rem;
}
.dropdown-menu a:hover {
  background: var(--bg-hover);
  color: var(--link-color);
}
.dropdown-divider {
  border-top: 1px solid var(--border-color);
  margin: 6px 8px;
}

.icon-btn {
  background: var(--bg-card);
  border: 1px solid var(--border-strong);
  color: var(--text-primary);
  border-radius: 8px;
  padding: 4px 10px;
  font-size: 0.78rem;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 30px;
}
.icon-btn:hover { background: var(--bg-subtle); }

/* Hero Search Band (Exact Etherscan deep navy wave grid) */
.hero {
  background:
    radial-gradient(circle at 80% 20%, rgba(7, 132, 195, 0.22), transparent 45%),
    radial-gradient(rgba(255, 255, 255, 0.06) 1px, transparent 1px),
    linear-gradient(135deg, var(--bg-hero-start) 0%, var(--bg-hero-end) 100%);
  background-size: auto, 24px 24px, auto;
  color: #ffffff;
  padding: 36px 0 80px;
  position: relative;
}
.hero h1 {
  margin: 0 0 14px;
  font-size: 1.25rem;
  font-weight: 500;
  letter-spacing: -0.01em;
}
.hero-search {
  display: flex;
  max-width: 780px;
  background: #ffffff;
  border-radius: 10px;
  padding: 4px;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.24);
  border: 1px solid rgba(255, 255, 255, 0.14);
}
.hero-search select {
  border: none;
  background: transparent;
  padding: 8px 10px;
  color: #212529;
  font-size: 0.85rem;
  border-right: 1px solid #e9ecef;
  outline: none;
  cursor: pointer;
}
.hero-search input {
  flex: 1;
  border: none;
  padding: 9px 14px;
  font-size: 0.9rem;
  color: #212529;
  outline: none;
}
.hero-search button {
  background: #0784c3;
  color: #ffffff;
  border: none;
  border-radius: 7px;
  padding: 8px 14px;
  font-weight: 600;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.hero-search button:hover { background: #066a9c; }
.hero-sub {
  margin-top: 10px;
  font-size: 0.8rem;
  color: rgba(255, 255, 255, 0.72);
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.hero-badge {
  background: rgba(255, 255, 255, 0.12);
  border: 1px solid rgba(255, 255, 255, 0.18);
  padding: 2px 8px;
  border-radius: 6px;
  font-size: 0.74rem;
  color: #e2e8f0;
}

/* Cards & Grids */
.card {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-radius: 12px;
  box-shadow: var(--shadow-card);
}
.card-header {
  padding: 13px 16px;
  border-bottom: 1px solid var(--border-color);
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-weight: 600;
  font-size: 0.92rem;
}
.card-body { padding: 16px; }
.card-footer {
  padding: 12px 16px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-subtle);
  border-bottom-left-radius: 12px;
  border-bottom-right-radius: 12px;
  text-align: center;
  font-size: 0.76rem;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.card-footer a { color: var(--text-secondary); }
.card-footer a:hover { color: var(--link-color); }

/* Homepage 4-cell Overview Bar */
.overview-card {
  margin-top: -50px;
  position: relative;
  z-index: 2;
  display: grid;
  grid-template-columns: 1fr 1fr 1.15fr;
}
.overview-col {
  padding: 18px 20px;
  border-right: 1px solid var(--border-color);
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 14px;
}
.overview-col:last-child { border-right: none; }
.stat-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
}
.stat-item {
  display: flex;
  align-items: center;
  gap: 12px;
}
.stat-icon {
  width: 28px;
  height: 28px;
  color: var(--text-primary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  opacity: 0.82;
}
.stat-divider {
  border-top: 1px solid var(--border-color);
  padding-top: 14px;
}
.stat-label {
  font-size: 0.72rem;
  color: var(--text-secondary);
  text-transform: uppercase;
  letter-spacing: 0.03em;
  margin-bottom: 1px;
}
.stat-value {
  font-size: 0.94rem;
  font-weight: 500;
}

/* 2-col Homepage Feeds */
.feed-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
  margin-top: 18px;
}
.feed-row {
  display: grid;
  grid-template-columns: 44px 1.05fr 1.5fr auto;
  align-items: center;
  gap: 10px;
  padding: 11px 16px;
  border-bottom: 1px solid var(--border-color);
  font-size: 0.85rem;
}
.feed-row:last-child { border-bottom: none; }
.feed-icon {
  width: 42px;
  height: 42px;
  border-radius: 8px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-secondary);
}

/* 3-col Address / Token Summary Grid */
.summary-grid-3 {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 16px;
  margin-bottom: 18px;
}

/* Page Header */
.page-header {
  padding: 18px 0 14px;
  border-bottom: 1px solid var(--border-color);
  margin-bottom: 16px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.page-title {
  margin: 0;
  font-size: 1.15rem;
  font-weight: 600;
  display: flex;
  align-items: center;
  gap: 8px;
}

/* Tabs */
.tabs {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 14px;
  flex-wrap: wrap;
}
.tab {
  padding: 6px 12px;
  border-radius: 8px;
  font-size: 0.835rem;
  font-weight: 500;
  color: var(--text-primary);
  background: var(--bg-subtle);
  border: 1px solid transparent;
}
.tab:hover { background: var(--border-color); color: var(--text-primary); }
.tab.active {
  background: #0784c3;
  color: #ffffff;
}

/* Key-Value Detail Grid (Exact Etherscan /tx and /block density) */
.kv-list { padding: 8px 18px; }
.kv-row {
  display: grid;
  grid-template-columns: 270px 1fr;
  gap: 12px;
  padding: 9px 0;
  align-items: baseline;
  font-size: 0.875rem;
}
.kv-sep {
  border-top: 1px solid var(--border-color);
  margin: 8px 0;
}
.kv-label {
  color: var(--text-secondary);
  display: flex;
  align-items: center;
  gap: 6px;
}
.q-help {
  width: 15px;
  height: 15px;
  border-radius: 50%;
  border: 1px solid var(--border-strong);
  color: var(--text-muted);
  font-size: 0.68rem;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: help;
  flex-shrink: 0;
}
.kv-val { word-break: break-word; }

/* Dense Data Tables */
.table-wrap { overflow-x: auto; }
table.data-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.84rem;
}
table.data-table th {
  text-align: left;
  padding: 10px 12px;
  border-bottom: 1px solid var(--border-strong);
  color: var(--text-primary);
  font-weight: 600;
  font-size: 0.8rem;
  white-space: nowrap;
  background: var(--bg-card);
}
table.data-table td {
  padding: 10px 12px;
  border-bottom: 1px solid var(--border-color);
  vertical-align: middle;
  white-space: nowrap;
}
table.data-table tr:hover td { background: var(--bg-hover); }
.col-toggle { cursor: pointer; color: var(--link-color); user-select: none; }

/* Tx Preview Popover (Exact Etherscan eye-icon popover) */
.preview-btn {
  background: var(--bg-card);
  border: 1px solid var(--border-strong);
  color: var(--text-secondary);
  width: 26px;
  height: 26px;
  border-radius: 6px;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 0.78rem;
}
.preview-btn:hover { color: var(--link-color); border-color: var(--link-color); }
.popover-card {
  position: fixed;
  z-index: 100;
  width: 340px;
  background: var(--bg-card);
  border: 1px solid var(--border-strong);
  border-radius: 10px;
  box-shadow: var(--shadow-menu);
  padding: 14px;
  font-size: 0.8rem;
  display: none;
}
.popover-card.open { display: block; }
.popover-row {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  padding: 4px 0;
  border-bottom: 1px solid var(--border-color);
}
.popover-row:last-child { border-bottom: none; }

/* Pills & Badges */
.pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 8px;
  border-radius: 6px;
  font-size: 0.74rem;
  font-weight: 500;
  border: 1px solid var(--pill-neutral-bd);
  background: var(--pill-neutral-bg);
  color: var(--pill-neutral-fg);
  white-space: nowrap;
}
.pill-success {
  background: var(--pill-success-bg);
  color: var(--pill-success-fg);
  border-color: var(--pill-success-bd);
}
.pill-fail {
  background: var(--pill-fail-bg);
  color: var(--pill-fail-fg);
  border-color: var(--pill-fail-bd);
}
.pill-out {
  background: var(--pill-out-bg);
  color: var(--pill-out-fg);
  border-color: var(--pill-out-bd);
}
.pill-method {
  max-width: 118px;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: 0.73rem;
  padding: 3px 8px;
}
.pill-dir {
  min-width: 44px;
  justify-content: center;
  font-weight: 700;
  font-size: 0.69rem;
  text-transform: uppercase;
}
.label-tag {
  background: var(--bg-subtle);
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  padding: 2px 8px;
  font-size: 0.78rem;
  color: var(--text-primary);
}

/* Copy Button */
.copy-btn {
  background: transparent;
  border: none;
  color: var(--text-muted);
  cursor: pointer;
  padding: 0 3px;
  font-size: 0.78rem;
}
.copy-btn:hover { color: var(--link-color); }

/* Code / Input Box */
.code-box {
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  border-radius: 8px;
  padding: 10px 12px;
  font-family: var(--font-mono);
  font-size: 0.78rem;
  max-height: 240px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-all;
}

/* Progress Bar */
.progress {
  height: 5px;
  background: var(--border-color);
  border-radius: 99px;
  overflow: hidden;
  width: 90px;
  display: inline-block;
  vertical-align: middle;
  margin-left: 6px;
}
.progress > span {
  display: block;
  height: 100%;
  background: #0784c3;
}

/* Pagination */
.pager {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 0.78rem;
}
.pager a, .pager span {
  padding: 4px 10px;
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  background: var(--bg-card);
  color: var(--text-primary);
}
.pager a:hover { background: var(--bg-subtle); color: var(--link-color); }
.pager .disabled { opacity: 0.45; pointer-events: none; }

/* Trace Tree */
.trace-node {
  border-left: 2px solid var(--border-strong);
  padding-left: 12px;
  margin: 6px 0 6px 8px;
}

/* Token Holdings Dropdown */
.token-dropdown {
  width: 100%;
  padding: 7px 10px;
  border: 1px solid var(--border-strong);
  border-radius: 8px;
  background: var(--bg-subtle);
  color: var(--text-primary);
  font-size: 0.82rem;
}

/* Footer */
.footer {
  margin-top: 40px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-subtle);
  padding: 24px 0;
  color: var(--text-secondary);
  font-size: 0.8125rem;
}
.footer-inner {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
}

@media (max-width: 960px) {
  .overview-card, .feed-grid, .summary-grid-3 { grid-template-columns: 1fr; }
  .overview-col { border-right: none; border-bottom: 1px solid var(--border-color); }
  .kv-row { grid-template-columns: 1fr; gap: 4px; }
  .topbar-search { display: none; }
}
"#;

pub const INLINE_JS: &str = r#"
(function(){
  window.toggleTheme = function() {
    var cur = document.documentElement.getAttribute('data-theme') || 'light';
    var next = cur === 'dark' ? 'light' : 'dark';
    document.documentElement.setAttribute('data-theme', next);
    try { localStorage.setItem('ethrex_scan_theme', next); } catch(e) {}
  };

  var showUtc = false;
  window.toggleAgeUtc = function() {
    showUtc = !showUtc;
    document.querySelectorAll('[data-age][data-utc]').forEach(function(el) {
      el.textContent = showUtc ? el.getAttribute('data-utc') : el.getAttribute('data-age');
    });
    document.querySelectorAll('.age-header-label').forEach(function(el) {
      el.textContent = showUtc ? 'Date Time (UTC)' : 'Age';
    });
  };

  var showGasPrice = false;
  window.toggleFeeGas = function() {
    showGasPrice = !showGasPrice;
    document.querySelectorAll('[data-fee][data-gasprice]').forEach(function(el) {
      el.textContent = showGasPrice ? el.getAttribute('data-gasprice') : el.getAttribute('data-fee');
    });
    document.querySelectorAll('.fee-header-label').forEach(function(el) {
      el.textContent = showGasPrice ? 'Gas Price' : 'Txn Fee';
    });
  };

  window.copyText = function(btn, text) {
    if (!navigator.clipboard) return;
    navigator.clipboard.writeText(text).then(function() {
      var orig = btn.textContent;
      btn.textContent = '✓';
      setTimeout(function() { btn.textContent = orig; }, 1200);
    });
  };

  // Etherscan-exact Tx Preview eye-icon popover
  window.showTxPreview = function(btn) {
    var pop = document.getElementById('tx-preview-popover');
    if (!pop) return;
    var rect = btn.getBoundingClientRect();
    pop.innerHTML =
      '<div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">' +
        '<strong>Additional Info</strong>' +
        '<button type="button" class="copy-btn" onclick="closeTxPreview()">✕</button>' +
      '</div>' +
      '<div class="popover-row"><span class="muted">Status:</span><strong>' + btn.dataset.status + '</strong></div>' +
      '<div class="popover-row"><span class="muted">Method:</span><span class="pill">' + btn.dataset.method + '</span></div>' +
      '<div class="popover-row"><span class="muted">Transaction Fee:</span><span>' + btn.dataset.fee + ' ETH</span></div>' +
      '<div class="popover-row"><span class="muted">Gas Info:</span><span>' + btn.dataset.gas + '</span></div>' +
      '<div class="popover-row"><span class="muted">Nonce:</span><span>' + btn.dataset.nonce + ' (Pos ' + btn.dataset.pos + ')</span></div>' +
      (btn.dataset.action ? '<div style="margin-top:8px;padding-top:6px;border-top:1px solid var(--border-color);"><div class="muted xsmall">Action</div><div>' + btn.dataset.action + '</div></div>' : '') +
      '<div style="margin-top:8px;"><a href="/tx/' + btn.dataset.hash + '">See more details →</a></div>';
    pop.style.left = Math.min(rect.right + 8, window.innerWidth - 360) + 'px';
    pop.style.top = Math.min(rect.top, window.innerHeight - 240) + 'px';
    pop.classList.add('open');
  };
  window.closeTxPreview = function() {
    var pop = document.getElementById('tx-preview-popover');
    if (pop) pop.classList.remove('open');
  };
  document.addEventListener('click', function(e) {
    var pop = document.getElementById('tx-preview-popover');
    if (pop && pop.classList.contains('open') && !pop.contains(e.target) && !e.target.closest('.preview-btn')) {
      pop.classList.remove('open');
    }
  });

  // View Input Data As switcher (Default / UTF-8 / Original)
  window.switchInputMode = function(mode) {
    ['default', 'utf8', 'original'].forEach(function(m) {
      var el = document.getElementById('input-view-' + m);
      if (el) el.style.display = (m === mode) ? 'block' : 'none';
    });
  };

  // Log Data Hex <-> Dec switcher
  window.toggleLogData = function(btn, id) {
    var hexEl = document.getElementById('log-hex-' + id);
    var decEl = document.getElementById('log-dec-' + id);
    if (!hexEl || !decEl) return;
    var showingDec = decEl.style.display === 'block';
    decEl.style.display = showingDec ? 'none' : 'block';
    hexEl.style.display = showingDec ? 'block' : 'none';
    btn.textContent = showingDec ? 'Dec' : 'Hex';
  };

  // Keyboard shortcut '/' or Cmd+K -> focus search
  document.addEventListener('keydown', function(e) {
    if ((e.key === '/' && document.activeElement.tagName !== 'INPUT' && document.activeElement.tagName !== 'TEXTAREA') || ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k')) {
      var input = document.querySelector('input[name="q"]');
      if (input) { e.preventDefault(); input.focus(); input.select(); }
    }
  });

  // Live SSE indicator
  if (document.getElementById('live-feed-indicator')) {
    try {
      var es = new EventSource('/events/live');
      es.addEventListener('block', function(ev) {
        var data = JSON.parse(ev.data);
        var ind = document.getElementById('live-feed-indicator');
        if (ind && data.block) {
          ind.textContent = 'Live • Block #' + data.block.number;
          ind.className = 'pill pill-success';
        }
      });
    } catch(e) {}
  }
})();
"#;
