pub const STYLESHEET: &str = r#"
:root {
  --bg-canvas: #f4f6f9;
  --bg-card: #ffffff;
  --bg-subtle: #f8fafc;
  --bg-hover: #f1f5f9;
  --bg-hero-start: #080c14;
  --bg-hero-end: #0f172a;
  --border-color: #e2e8f0;
  --border-strong: #cbd5e1;
  --text-primary: #0f172a;
  --text-secondary: #475569;
  --text-muted: #64748b;
  --accent: #2563eb;
  --accent-hover: #1d4ed8;
  --accent-soft: rgba(37, 99, 235, 0.1);
  --link-color: #2563eb;
  --link-hover: #1d4ed8;
  --shadow-card: 0 1px 2px rgba(15, 23, 42, 0.04), 0 8px 20px -12px rgba(15, 23, 42, 0.09);
  --shadow-menu: 0 10px 30px -5px rgba(15, 23, 42, 0.16), 0 4px 10px -2px rgba(15, 23, 42, 0.06);
  --pill-success-bg: #ecfdf5;
  --pill-success-fg: #047857;
  --pill-success-bd: #a7f3d0;
  --pill-fail-bg: #fef2f2;
  --pill-fail-fg: #b91c1c;
  --pill-fail-bd: #fecaca;
  --pill-out-bg: #fffbeb;
  --pill-out-fg: #b45309;
  --pill-out-bd: #fde68a;
  --pill-neutral-bg: #f8fafc;
  --pill-neutral-fg: #1e293b;
  --pill-neutral-bd: #e2e8f0;
  --font-sans: "Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
  --font-mono: "JetBrains Mono", ui-monospace, SFMono-Regular, "Roboto Mono", Menlo, Monaco, Consolas, monospace;
}

[data-theme="dark"] {
  --bg-canvas: #090b10;
  --bg-card: #0f131a;
  --bg-subtle: #151a24;
  --bg-hover: #1a2130;
  --bg-hero-start: #05070b;
  --bg-hero-end: #0c1220;
  --border-color: #1e2533;
  --border-strong: #2c3648;
  --text-primary: #f1f5f9;
  --text-secondary: #94a3b8;
  --text-muted: #64748b;
  --accent: #3b82f6;
  --accent-hover: #60a5fa;
  --accent-soft: rgba(59, 130, 246, 0.15);
  --link-color: #60a5fa;
  --link-hover: #93c5fd;
  --shadow-card: 0 1px 2px rgba(0, 0, 0, 0.4), 0 12px 24px -12px rgba(0, 0, 0, 0.55);
  --shadow-menu: 0 12px 32px rgba(0, 0, 0, 0.65);
  --pill-success-bg: rgba(16, 185, 129, 0.14);
  --pill-success-fg: #34d399;
  --pill-success-bd: rgba(16, 185, 129, 0.3);
  --pill-fail-bg: rgba(239, 68, 68, 0.14);
  --pill-fail-fg: #f87171;
  --pill-fail-bd: rgba(239, 68, 68, 0.3);
  --pill-out-bg: rgba(245, 158, 11, 0.14);
  --pill-out-fg: #fbbf24;
  --pill-out-bd: rgba(245, 158, 11, 0.3);
  --pill-neutral-bg: #151a24;
  --pill-neutral-fg: #e2e8f0;
  --pill-neutral-bd: #283142;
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
  font-feature-settings: "cv02", "cv03", "cv04", "cv11";
}
a { color: var(--link-color); text-decoration: none; transition: color 0.12s ease; }
a:hover { color: var(--link-hover); text-decoration: none; }
.mono {
  font-family: var(--font-mono);
  font-size: 0.82rem;
  font-variant-numeric: tabular-nums;
}
.num { font-variant-numeric: tabular-nums; }
.muted { color: var(--text-secondary); }
.small { font-size: 0.8125rem; }
.xsmall { font-size: 0.74rem; }

.container {
  max-width: 1400px;
  margin: 0 auto;
  padding: 0 18px;
}

/* Live emerald pulse dot */
.pulse-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #10b981;
  display: inline-block;
  box-shadow: 0 0 0 0 rgba(16, 185, 129, 0.55);
  animation: pulse-ring 2s infinite;
}
@keyframes pulse-ring {
  0% { box-shadow: 0 0 0 0 rgba(16, 185, 129, 0.55); }
  70% { box-shadow: 0 0 0 6px rgba(16, 185, 129, 0); }
  100% { box-shadow: 0 0 0 0 rgba(16, 185, 129, 0); }
}

/* Top Utility Bar (40px crisp telemetry strip) */
.topbar {
  background: var(--bg-card);
  border-bottom: 1px solid var(--border-color);
  height: 40px;
  display: flex;
  align-items: center;
  font-size: 0.8rem;
  font-variant-numeric: tabular-nums;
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
  gap: 18px;
  color: var(--text-secondary);
  white-space: nowrap;
}
.topbar-metrics .up { color: #10b981; font-weight: 600; }
.topbar-metrics .down { color: #ef4444; font-weight: 600; }
.topbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
.topbar-search {
  display: flex;
  align-items: center;
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  border-radius: 8px;
  padding: 2px 8px;
  width: 360px;
  max-width: 38vw;
  transition: border-color 0.15s ease, box-shadow 0.15s ease, background 0.15s ease;
}
.topbar-search:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
  background: var(--bg-card);
}
.topbar-search input {
  border: none;
  background: transparent;
  color: var(--text-primary);
  font-size: 0.8rem;
  width: 100%;
  outline: none;
  padding: 3px 6px;
}
.topbar-search .kbd {
  font-size: 0.68rem;
  font-family: var(--font-mono);
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--bg-card);
  border: 1px solid var(--border-strong);
  color: var(--text-muted);
}

/* Primary Navbar */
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
  gap: 10px;
  font-weight: 700;
  font-size: 1.12rem;
  color: var(--text-primary);
  letter-spacing: -0.025em;
}
.brand-mark {
  width: 28px;
  height: 28px;
  border-radius: 8px;
  background: linear-gradient(135deg, #0f172a 0%, #2563eb 100%);
  color: #ffffff;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 2px 6px rgba(37, 99, 235, 0.28);
}
.brand-sub {
  font-size: 0.68rem;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  padding: 2px 6px;
  border-radius: 5px;
  background: var(--accent-soft);
  color: var(--accent);
}
.nav-links {
  display: flex;
  align-items: center;
  gap: 2px;
  font-size: 0.86rem;
}
.nav-item { position: relative; }
.nav-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 15px 12px;
  color: var(--text-secondary);
  font-weight: 500;
}
.nav-link:hover, .nav-link.active { color: var(--text-primary); }
.nav-link.active {
  color: var(--accent);
}
.dropdown-menu {
  display: none;
  position: absolute;
  top: 100%;
  left: 0;
  min-width: 235px;
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-top: 2px solid var(--accent);
  border-radius: 0 0 10px 10px;
  box-shadow: var(--shadow-menu);
  padding: 6px;
  z-index: 50;
}
.nav-item:hover .dropdown-menu,
.nav-item:focus-within .dropdown-menu {
  display: block;
}
.dropdown-menu a {
  display: block;
  padding: 7px 11px;
  border-radius: 6px;
  color: var(--text-primary);
  font-size: 0.825rem;
  font-weight: 400;
}
.dropdown-menu a:hover {
  background: var(--bg-hover);
  color: var(--accent);
}
.dropdown-divider {
  border-top: 1px solid var(--border-color);
  margin: 5px 8px;
}

.icon-btn {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  color: var(--text-primary);
  border-radius: 8px;
  padding: 4px 10px;
  font-size: 0.775rem;
  font-weight: 500;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 29px;
  transition: border-color 0.12s ease, background 0.12s ease;
}
.icon-btn:hover {
  background: var(--bg-subtle);
  border-color: var(--border-strong);
}

/* Obsidian + Electric Cobalt Hero */
.hero {
  background:
    radial-gradient(ellipse 60% 80% at 78% 10%, rgba(37, 99, 235, 0.24), transparent 65%),
    radial-gradient(ellipse 40% 60% at 15% 85%, rgba(14, 165, 233, 0.12), transparent 60%),
    linear-gradient(to right, rgba(255, 255, 255, 0.035) 1px, transparent 1px),
    linear-gradient(to bottom, rgba(255, 255, 255, 0.035) 1px, transparent 1px),
    linear-gradient(180deg, var(--bg-hero-start) 0%, var(--bg-hero-end) 100%);
  background-size: auto, auto, 32px 32px, 32px 32px, auto;
  color: #f8fafc;
  padding: 34px 0 80px;
  position: relative;
  border-bottom: 1px solid rgba(148, 163, 184, 0.14);
}
.hero h1 {
  margin: 0 0 14px;
  font-size: 1.32rem;
  font-weight: 600;
  letter-spacing: -0.025em;
  color: #ffffff;
}
.hero-search {
  display: flex;
  max-width: 790px;
  background: #ffffff;
  border-radius: 10px;
  padding: 4px;
  box-shadow: 0 12px 32px rgba(2, 6, 23, 0.42), 0 0 0 1px rgba(255, 255, 255, 0.12);
}
.hero-search:focus-within {
  box-shadow: 0 12px 32px rgba(2, 6, 23, 0.42), 0 0 0 3px rgba(59, 130, 246, 0.45);
}
.hero-search select {
  border: none;
  background: transparent;
  padding: 8px 10px;
  color: #0f172a;
  font-size: 0.84rem;
  font-weight: 500;
  border-right: 1px solid #e2e8f0;
  outline: none;
  cursor: pointer;
}
.hero-search input {
  flex: 1;
  border: none;
  padding: 9px 14px;
  font-size: 0.9rem;
  color: #0f172a;
  outline: none;
}
.hero-search button {
  background: #2563eb;
  color: #ffffff;
  border: none;
  border-radius: 7px;
  padding: 8px 16px;
  font-weight: 600;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition: background 0.12s ease;
}
.hero-search button:hover { background: #1d4ed8; }
.hero-sub {
  margin-top: 12px;
  font-size: 0.78rem;
  color: #94a3b8;
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.hero-badge {
  background: rgba(15, 23, 42, 0.7);
  border: 1px solid rgba(148, 163, 184, 0.22);
  padding: 2px 8px;
  border-radius: 6px;
  font-family: var(--font-mono);
  font-size: 0.72rem;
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
  font-size: 0.9rem;
  letter-spacing: -0.01em;
}
.card-body { padding: 16px; }
.card-footer {
  padding: 11px 16px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-subtle);
  border-bottom-left-radius: 12px;
  border-bottom-right-radius: 12px;
  text-align: center;
  font-size: 0.74rem;
  font-weight: 600;
  letter-spacing: 0.05em;
  text-transform: uppercase;
}
.card-footer a { color: var(--text-secondary); }
.card-footer a:hover { color: var(--accent); }

/* Homepage 4-cell Overview Bar */
.overview-card {
  margin-top: -50px;
  position: relative;
  z-index: 2;
  display: grid;
  grid-template-columns: 1fr 1fr 1.15fr;
  font-variant-numeric: tabular-nums;
}
.overview-col {
  padding: 17px 20px;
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
  width: 32px;
  height: 32px;
  border-radius: 8px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  color: var(--text-primary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.stat-divider {
  border-top: 1px solid var(--border-color);
  padding-top: 14px;
}
.stat-label {
  font-size: 0.7rem;
  font-weight: 600;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.05em;
  margin-bottom: 2px;
}
.stat-value {
  font-size: 0.94rem;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.01em;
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
  grid-template-columns: 42px 1.05fr 1.5fr auto;
  align-items: center;
  gap: 10px;
  padding: 11px 16px;
  border-bottom: 1px solid var(--border-color);
  font-size: 0.84rem;
  font-variant-numeric: tabular-nums;
  transition: background 0.1s ease;
}
.feed-row:hover { background: var(--bg-hover); }
.feed-row:last-child { border-bottom: none; }
.feed-icon {
  width: 40px;
  height: 40px;
  border-radius: 9px;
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
  letter-spacing: -0.02em;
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
  font-size: 0.825rem;
  font-weight: 500;
  color: var(--text-secondary);
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  transition: all 0.12s ease;
}
.tab:hover {
  background: var(--bg-subtle);
  color: var(--text-primary);
  border-color: var(--border-strong);
}
.tab.active {
  background: var(--accent);
  color: #ffffff;
  border-color: var(--accent);
}

/* Key-Value Detail Grid (Bloomberg / Etherscan Density) */
.kv-list { padding: 8px 18px; }
.kv-row {
  display: grid;
  grid-template-columns: 270px 1fr;
  gap: 12px;
  padding: 9px 0;
  align-items: baseline;
  font-size: 0.865rem;
  font-variant-numeric: tabular-nums;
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
  font-weight: 500;
}
.q-help {
  width: 15px;
  height: 15px;
  border-radius: 50%;
  border: 1px solid var(--border-strong);
  color: var(--text-muted);
  font-size: 0.66rem;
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
  font-size: 0.835rem;
  font-variant-numeric: tabular-nums;
}
table.data-table th {
  text-align: left;
  padding: 10px 12px;
  border-bottom: 1px solid var(--border-color);
  color: var(--text-muted);
  font-weight: 600;
  font-size: 0.74rem;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  white-space: nowrap;
  background: var(--bg-subtle);
}
table.data-table td {
  padding: 10px 12px;
  border-bottom: 1px solid var(--border-color);
  vertical-align: middle;
  white-space: nowrap;
}
table.data-table tr:hover td { background: var(--bg-hover); }
.col-toggle { cursor: pointer; color: var(--accent); user-select: none; }

/* Tx Preview Popover */
.preview-btn {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  color: var(--text-muted);
  width: 26px;
  height: 26px;
  border-radius: 6px;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 0.78rem;
  transition: all 0.12s ease;
}
.preview-btn:hover { color: var(--accent); border-color: var(--accent); background: var(--accent-soft); }
.popover-card {
  position: fixed;
  z-index: 100;
  width: 345px;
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
  padding: 5px 0;
  border-bottom: 1px solid var(--border-color);
}
.popover-row:last-child { border-bottom: none; }

/* Pills & Badges */
.pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 2px 8px;
  border-radius: 6px;
  font-size: 0.73rem;
  font-weight: 500;
  border: 1px solid var(--pill-neutral-bd);
  background: var(--pill-neutral-bg);
  color: var(--pill-neutral-fg);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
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
  max-width: 120px;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: 0.72rem;
  padding: 3px 8px;
  font-family: var(--font-mono);
}
.pill-dir {
  min-width: 44px;
  justify-content: center;
  font-weight: 700;
  font-size: 0.68rem;
  letter-spacing: 0.03em;
  text-transform: uppercase;
}
.label-tag {
  background: var(--accent-soft);
  border: 1px solid rgba(37, 99, 235, 0.25);
  border-radius: 6px;
  padding: 2px 8px;
  font-size: 0.78rem;
  font-weight: 500;
  color: var(--accent);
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
.copy-btn:hover { color: var(--accent); }

/* Code / Input Box */
.code-box {
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  border-radius: 8px;
  padding: 10px 12px;
  font-family: var(--font-mono);
  font-size: 0.775rem;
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
  width: 88px;
  display: inline-block;
  vertical-align: middle;
  margin-left: 6px;
}
.progress > span {
  display: block;
  height: 100%;
  background: var(--accent);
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
  border: 1px solid var(--border-color);
  border-radius: 7px;
  background: var(--bg-card);
  color: var(--text-primary);
  font-weight: 500;
}
.pager a:hover { background: var(--bg-subtle); border-color: var(--border-strong); color: var(--accent); }
.pager .disabled { opacity: 0.4; pointer-events: none; }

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
  border: 1px solid var(--border-color);
  border-radius: 8px;
  background: var(--bg-subtle);
  color: var(--text-primary);
  font-size: 0.82rem;
}

/* Footer */
.footer {
  margin-top: 44px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-card);
  padding: 22px 0;
  color: var(--text-secondary);
  font-size: 0.8rem;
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

  window.showTxPreview = function(btn) {
    var pop = document.getElementById('tx-preview-popover');
    if (!pop) return;
    var rect = btn.getBoundingClientRect();
    pop.innerHTML =
      '<div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">' +
        '<strong>Transaction Preview</strong>' +
        '<button type="button" class="copy-btn" onclick="closeTxPreview()">✕</button>' +
      '</div>' +
      '<div class="popover-row"><span class="muted">Status:</span><strong>' + btn.dataset.status + '</strong></div>' +
      '<div class="popover-row"><span class="muted">Method:</span><span class="pill">' + btn.dataset.method + '</span></div>' +
      '<div class="popover-row"><span class="muted">Transaction Fee:</span><span>' + btn.dataset.fee + ' ETH</span></div>' +
      '<div class="popover-row"><span class="muted">Gas Info:</span><span>' + btn.dataset.gas + '</span></div>' +
      '<div class="popover-row"><span class="muted">Nonce:</span><span>' + btn.dataset.nonce + ' (Pos ' + btn.dataset.pos + ')</span></div>' +
      (btn.dataset.action ? '<div style="margin-top:8px;padding-top:6px;border-top:1px solid var(--border-color);"><div class="muted xsmall">Action</div><div>' + btn.dataset.action + '</div></div>' : '') +
      '<div style="margin-top:8px;"><a href="/tx/' + btn.dataset.hash + '">See full details →</a></div>';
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

  window.switchInputMode = function(mode) {
    ['default', 'utf8', 'original'].forEach(function(m) {
      var el = document.getElementById('input-view-' + m);
      if (el) el.style.display = (m === mode) ? 'block' : 'none';
    });
  };

  window.toggleLogData = function(btn, id) {
    var hexEl = document.getElementById('log-hex-' + id);
    var decEl = document.getElementById('log-dec-' + id);
    if (!hexEl || !decEl) return;
    var showingDec = decEl.style.display === 'block';
    decEl.style.display = showingDec ? 'none' : 'block';
    hexEl.style.display = showingDec ? 'block' : 'none';
    btn.textContent = showingDec ? 'Dec' : 'Hex';
  };

  document.addEventListener('keydown', function(e) {
    if ((e.key === '/' && document.activeElement.tagName !== 'INPUT' && document.activeElement.tagName !== 'TEXTAREA') || ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k')) {
      var input = document.querySelector('input[name="q"]');
      if (input) { e.preventDefault(); input.focus(); input.select(); }
    }
  });

  if (document.getElementById('live-feed-indicator')) {
    try {
      var es = new EventSource('/events/live');
      es.addEventListener('block', function(ev) {
        var data = JSON.parse(ev.data);
        var ind = document.getElementById('live-feed-indicator');
        if (ind && data.block) {
          ind.innerHTML = '<span class="pulse-dot"></span> Live • #' + data.block.number;
          ind.className = 'pill pill-success';
        }
      });
    } catch(e) {}
  }
})();
"#;
