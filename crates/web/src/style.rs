pub const STYLESHEET: &str = r#"
:root {
  --bg-canvas: #fafafa;
  --bg-card: #ffffff;
  --bg-subtle: #f4f4f5;
  --bg-hover: #f4f4f5;
  --border-color: #e4e4e7;
  --border-strong: #d4d4d8;
  --text-primary: #09090b;
  --text-secondary: #52525b;
  --text-muted: #71717a;
  --ink: #18181b;
  --ink-hover: #27272a;
  --accent: #059669;
  --accent-hover: #047857;
  --accent-soft: rgba(5, 150, 105, 0.08);
  --accent-ring: rgba(5, 150, 105, 0.22);
  --link-color: #047857;
  --link-hover: #065f46;
  --shadow-card: 0 1px 2px rgba(9, 9, 11, 0.04);
  --shadow-menu: 0 10px 28px -4px rgba(9, 9, 11, 0.12), 0 2px 6px rgba(9, 9, 11, 0.06);
  --pill-success-bg: #ecfdf5;
  --pill-success-fg: #047857;
  --pill-success-bd: #a7f3d0;
  --pill-fail-bg: #fef2f2;
  --pill-fail-fg: #b91c1c;
  --pill-fail-bd: #fecaca;
  --pill-out-bg: #fffbeb;
  --pill-out-fg: #b45309;
  --pill-out-bd: #fde68a;
  --pill-info-bg: #f4f4f5;
  --pill-info-fg: #18181b;
  --pill-info-bd: #d4d4d8;
  --pill-violet-bg: #faf5ff;
  --pill-violet-fg: #6b21a8;
  --pill-violet-bd: #e9d5ff;
  --pill-neutral-bg: #f4f4f5;
  --pill-neutral-fg: #27272a;
  --pill-neutral-bd: #e4e4e7;
  --font-sans: "Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
  --font-mono: "JetBrains Mono", ui-monospace, SFMono-Regular, "Roboto Mono", Menlo, Monaco, Consolas, monospace;
}

[data-theme="dark"] {
  --bg-canvas: #09090b;
  --bg-card: #111113;
  --bg-subtle: #18181b;
  --bg-hover: #1f1f23;
  --border-color: #27272a;
  --border-strong: #3f3f46;
  --text-primary: #fafafa;
  --text-secondary: #a1a1aa;
  --text-muted: #71717a;
  --ink: #fafafa;
  --ink-hover: #e4e4e7;
  --accent: #10b981;
  --accent-hover: #34d399;
  --accent-soft: rgba(16, 185, 129, 0.12);
  --accent-ring: rgba(16, 185, 129, 0.28);
  --link-color: #34d399;
  --link-hover: #6ee7b7;
  --shadow-card: 0 1px 2px rgba(0, 0, 0, 0.45);
  --shadow-menu: 0 14px 36px rgba(0, 0, 0, 0.72);
  --pill-success-bg: rgba(16, 185, 129, 0.14);
  --pill-success-fg: #34d399;
  --pill-success-bd: rgba(16, 185, 129, 0.3);
  --pill-fail-bg: rgba(239, 68, 68, 0.14);
  --pill-fail-fg: #f87171;
  --pill-fail-bd: rgba(239, 68, 68, 0.3);
  --pill-out-bg: rgba(245, 158, 11, 0.14);
  --pill-out-fg: #fbbf24;
  --pill-out-bd: rgba(245, 158, 11, 0.3);
  --pill-info-bg: #18181b;
  --pill-info-fg: #e4e4e7;
  --pill-info-bd: #3f3f46;
  --pill-violet-bg: rgba(168, 85, 247, 0.14);
  --pill-violet-fg: #c084fc;
  --pill-violet-bd: rgba(168, 85, 247, 0.3);
  --pill-neutral-bg: #18181b;
  --pill-neutral-fg: #e4e4e7;
  --pill-neutral-bd: #27272a;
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
  -moz-osx-font-smoothing: grayscale;
  font-feature-settings: "cv02", "cv03", "cv04", "cv11";
}
a { color: var(--link-color); text-decoration: none; transition: color 0.12s ease; }
a:hover { color: var(--link-hover); text-decoration: underline; text-underline-offset: 2px; }
.nav-link:hover, .brand:hover, .tab:hover, .icon-btn:hover, .dropdown-menu a:hover, .pager a:hover, .hero-chip:hover, .card-footer a:hover {
  text-decoration: none;
}
.mono {
  font-family: var(--font-mono);
  font-size: 0.81rem;
  font-variant-numeric: tabular-nums;
}
.num { font-variant-numeric: tabular-nums; }
.muted { color: var(--text-secondary); }
.small { font-size: 0.8125rem; }
.xsmall { font-size: 0.74rem; }

.container {
  max-width: 1400px;
  margin: 0 auto;
  padding: 0 20px;
}

/* Animated emerald live pulse dot */
.pulse-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #10b981;
  display: inline-block;
  flex-shrink: 0;
  box-shadow: 0 0 0 0 rgba(16, 185, 129, 0.55);
  animation: pulse-ring 2s infinite;
}
@keyframes pulse-ring {
  0% { box-shadow: 0 0 0 0 rgba(16, 185, 129, 0.55); }
  70% { box-shadow: 0 0 0 6px rgba(16, 185, 129, 0); }
  100% { box-shadow: 0 0 0 0 rgba(16, 185, 129, 0); }
}

/* Slim Telemetry Bar */
.topbar {
  background: var(--bg-canvas);
  border-bottom: 1px solid var(--border-color);
  height: 36px;
  display: flex;
  align-items: center;
  font-size: 0.775rem;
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
  gap: 14px;
  color: var(--text-secondary);
  white-space: nowrap;
}
.topbar-sep {
  width: 1px;
  height: 12px;
  background: var(--border-strong);
}
.topbar-metrics .up { color: #059669; font-weight: 600; }
[data-theme="dark"] .topbar-metrics .up { color: #34d399; }
.topbar-metrics .down { color: #dc2626; font-weight: 600; }
.topbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
.topbar-search {
  display: flex;
  align-items: center;
  gap: 6px;
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-radius: 7px;
  padding: 1px 8px;
  width: 360px;
  max-width: 38vw;
  color: var(--text-muted);
  transition: border-color 0.14s ease, box-shadow 0.14s ease;
}
.topbar-search:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}
.topbar-search input {
  border: none;
  background: transparent;
  color: var(--text-primary);
  font-size: 0.78rem;
  width: 100%;
  outline: none;
  padding: 3px 2px;
}
.topbar-search .kbd {
  font-size: 0.65rem;
  font-family: var(--font-mono);
  padding: 0 5px;
  border-radius: 4px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-strong);
  color: var(--text-muted);
}

/* Crisp Architectural Navbar */
.navbar {
  background: var(--bg-card);
  border-bottom: 1px solid var(--border-color);
  height: 54px;
  display: flex;
  align-items: center;
  position: sticky;
  top: 0;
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
  font-size: 1.06rem;
  color: var(--text-primary);
  letter-spacing: -0.03em;
}
.brand-mark {
  width: 26px;
  height: 26px;
  border-radius: 6px;
  background: var(--ink);
  color: var(--bg-card);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.brand-sub {
  font-size: 0.64rem;
  font-family: var(--font-mono);
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  padding: 1px 6px;
  border-radius: 4px;
  border: 1px solid var(--border-strong);
  color: var(--text-secondary);
}
.nav-links {
  display: flex;
  align-items: center;
  gap: 2px;
  font-size: 0.845rem;
}
.nav-item { position: relative; }
.nav-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 16px 11px;
  color: var(--text-secondary);
  font-weight: 500;
}
.nav-link:hover { color: var(--text-primary); }
.nav-link.active { color: var(--text-primary); font-weight: 600; }
.dropdown-menu {
  display: none;
  position: absolute;
  top: 100%;
  left: 0;
  min-width: 235px;
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-radius: 9px;
  box-shadow: var(--shadow-menu);
  padding: 5px;
  z-index: 50;
}
.nav-item:hover .dropdown-menu,
.nav-item:focus-within .dropdown-menu {
  display: block;
}
.dropdown-menu a {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 7px 10px;
  border-radius: 6px;
  color: var(--text-primary);
  font-size: 0.82rem;
}
.dropdown-menu a:hover {
  background: var(--bg-hover);
  color: var(--accent);
}
.dropdown-divider {
  border-top: 1px solid var(--border-color);
  margin: 4px 6px;
}

.icon-btn {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  color: var(--text-primary);
  border-radius: 7px;
  padding: 3px 9px;
  font-size: 0.76rem;
  font-weight: 500;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  transition: border-color 0.12s ease, background 0.12s ease;
}
.icon-btn:hover {
  background: var(--bg-subtle);
  border-color: var(--border-strong);
}

/* Flat Editorial Command Header (Unmistakably Original — Zero Dark-Blue Banner Clone) */
.cmd-header {
  background:
    radial-gradient(var(--border-color) 1px, transparent 1px),
    var(--bg-card);
  background-size: 20px 20px, auto;
  border-bottom: 1px solid var(--border-color);
  padding: 28px 0 26px;
}
.cmd-top {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
  margin-bottom: 14px;
}
.cmd-title {
  margin: 0;
  font-size: 1.45rem;
  font-weight: 700;
  letter-spacing: -0.035em;
  color: var(--text-primary);
}
.cmd-subtitle {
  font-size: 0.83rem;
  color: var(--text-secondary);
}
.cmd-search {
  display: flex;
  align-items: center;
  background: var(--bg-card);
  border: 1px solid var(--border-strong);
  border-radius: 10px;
  padding: 4px;
  box-shadow: 0 2px 10px rgba(9, 9, 11, 0.05);
  transition: border-color 0.14s ease, box-shadow 0.14s ease;
}
.cmd-search:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}
.cmd-search select {
  border: none;
  background: transparent;
  padding: 8px 11px;
  color: var(--text-primary);
  font-size: 0.83rem;
  font-weight: 500;
  border-right: 1px solid var(--border-color);
  outline: none;
  cursor: pointer;
}
.cmd-search input {
  flex: 1;
  border: none;
  background: transparent;
  padding: 9px 13px;
  font-size: 0.9rem;
  color: var(--text-primary);
  outline: none;
}
.cmd-kbd {
  font-size: 0.69rem;
  font-family: var(--font-mono);
  padding: 2px 7px;
  border-radius: 5px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  color: var(--text-muted);
  margin-right: 6px;
}
.cmd-search button {
  background: var(--ink);
  color: var(--bg-card);
  border: none;
  border-radius: 7px;
  padding: 8px 16px;
  font-size: 0.83rem;
  font-weight: 600;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  transition: opacity 0.12s ease;
}
.cmd-search button:hover { opacity: 0.88; }
.cmd-chips {
  margin-top: 12px;
  font-size: 0.765rem;
  color: var(--text-muted);
  display: flex;
  align-items: center;
  gap: 7px;
  flex-wrap: wrap;
}
.hero-chip {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  padding: 2px 10px;
  border-radius: 99px;
  font-size: 0.73rem;
  font-weight: 500;
  color: var(--text-secondary);
  transition: all 0.12s ease;
}
.hero-chip:hover {
  border-color: var(--accent);
  color: var(--accent);
  background: var(--accent-soft);
}

/* Modular 4-Column Bento Metrics Strip */
.bento-strip {
  display: grid;
  grid-template-columns: repeat(3, 1fr) 1.35fr;
  gap: 12px;
  margin-top: 18px;
  font-variant-numeric: tabular-nums;
}
.bento-cell {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-radius: 10px;
  padding: 15px 16px;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 10px;
  box-shadow: var(--shadow-card);
}
.bento-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.bento-big {
  font-size: 1.22rem;
  font-weight: 700;
  letter-spacing: -0.025em;
  color: var(--text-primary);
}
.bento-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--border-color);
  font-size: 0.78rem;
  color: var(--text-secondary);
}

/* Cards & Grids */
.card {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-radius: 10px;
  box-shadow: var(--shadow-card);
}
.card-header {
  padding: 12px 16px;
  border-bottom: 1px solid var(--border-color);
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-weight: 600;
  font-size: 0.88rem;
  letter-spacing: -0.015em;
}
.card-body { padding: 16px; }
.card-footer {
  padding: 10px 16px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-subtle);
  border-bottom-left-radius: 10px;
  border-bottom-right-radius: 10px;
  text-align: center;
  font-size: 0.72rem;
  font-family: var(--font-mono);
  font-weight: 600;
  letter-spacing: 0.05em;
  text-transform: uppercase;
}
.card-footer a { color: var(--text-secondary); }
.card-footer a:hover { color: var(--accent); }

.stat-label {
  font-size: 0.69rem;
  font-family: var(--font-mono);
  font-weight: 600;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.05em;
}
.stat-value {
  font-size: 0.96rem;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.015em;
}

/* 2-col Homepage Feeds */
.feed-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
  margin-top: 16px;
}
.feed-row {
  display: grid;
  grid-template-columns: 38px 1.08fr 1.58fr auto;
  align-items: center;
  gap: 11px;
  padding: 11px 16px;
  border-bottom: 1px solid var(--border-color);
  font-size: 0.835rem;
  font-variant-numeric: tabular-nums;
  transition: background 0.1s ease;
}
.feed-row:hover { background: var(--bg-hover); }
.feed-row:last-child { border-bottom: none; }
.feed-icon {
  width: 36px;
  height: 36px;
  border-radius: 8px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-secondary);
}
.feed-icon-block {
  color: var(--accent);
  background: var(--accent-soft);
  border-color: rgba(5, 150, 105, 0.2);
}

/* 3-col Address / Token Summary Grid */
.summary-grid-3 {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 14px;
  margin-bottom: 16px;
}

/* Page Header */
.page-header {
  padding: 20px 0 14px;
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
  font-size: 1.18rem;
  font-weight: 700;
  letter-spacing: -0.03em;
  display: flex;
  align-items: center;
  gap: 9px;
}
.addr-avatar {
  width: 26px;
  height: 26px;
  border-radius: 7px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-family: var(--font-mono);
  font-size: 0.7rem;
  font-weight: 700;
  color: #ffffff;
  flex-shrink: 0;
}

/* Tabs (Crisp Monochrome Ink Active State) */
.tabs {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 14px;
  flex-wrap: wrap;
}
.tab {
  padding: 6px 12px;
  border-radius: 7px;
  font-size: 0.82rem;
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
  background: var(--ink);
  color: var(--bg-card);
  border-color: var(--ink);
}

/* Highlighted Tx Action Banner */
.action-banner {
  background: var(--accent-soft);
  border: 1px solid rgba(5, 150, 105, 0.24);
  border-radius: 8px;
  padding: 9px 13px;
  display: flex;
  align-items: center;
  gap: 9px;
  font-weight: 500;
  color: var(--text-primary);
}

/* Key-Value Detail Grid */
.kv-list { padding: 8px 20px; }
.kv-row {
  display: grid;
  grid-template-columns: 265px 1fr;
  gap: 12px;
  padding: 9px 0;
  align-items: baseline;
  font-size: 0.86rem;
  font-variant-numeric: tabular-nums;
}
.kv-sep {
  border-top: 1px solid var(--border-color);
  margin: 7px 0;
}
.kv-label {
  color: var(--text-secondary);
  display: flex;
  align-items: center;
  gap: 7px;
  font-weight: 500;
}
.q-help {
  width: 15px;
  height: 15px;
  border-radius: 50%;
  border: 1px solid var(--border-strong);
  color: var(--text-muted);
  font-size: 0.64rem;
  font-weight: 600;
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
  font-size: 0.83rem;
  font-variant-numeric: tabular-nums;
}
table.data-table th {
  text-align: left;
  padding: 9px 13px;
  border-bottom: 1px solid var(--border-color);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-weight: 600;
  font-size: 0.7rem;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  white-space: nowrap;
  background: var(--bg-subtle);
}
table.data-table td {
  padding: 10px 13px;
  border-bottom: 1px solid var(--border-color);
  vertical-align: middle;
  white-space: nowrap;
}
table.data-table tbody tr:last-child td { border-bottom: none; }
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
  transition: all 0.12s ease;
}
.preview-btn:hover { color: var(--accent); border-color: var(--accent); background: var(--accent-soft); }
.popover-card {
  position: fixed;
  z-index: 100;
  width: 350px;
  background: var(--bg-card);
  border: 1px solid var(--border-strong);
  border-radius: 10px;
  box-shadow: var(--shadow-menu);
  padding: 14px 16px;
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
  border-radius: 5px;
  font-size: 0.72rem;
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
.pill-info {
  background: var(--pill-info-bg);
  color: var(--pill-info-fg);
  border-color: var(--pill-info-bd);
}
.pill-violet {
  background: var(--pill-violet-bg);
  color: var(--pill-violet-fg);
  border-color: var(--pill-violet-bd);
}
.pill-method {
  max-width: 124px;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: 0.71rem;
  padding: 2px 7px;
  font-family: var(--font-mono);
}
.pill-dir {
  min-width: 44px;
  justify-content: center;
  font-weight: 700;
  font-size: 0.67rem;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.label-tag {
  background: var(--accent-soft);
  border: 1px solid rgba(5, 150, 105, 0.25);
  border-radius: 5px;
  padding: 2px 8px;
  font-size: 0.77rem;
  font-weight: 500;
  color: var(--accent);
}

/* Copy Button */
.copy-btn {
  background: transparent;
  border: none;
  color: var(--text-muted);
  cursor: pointer;
  padding: 2px 3px;
  display: inline-flex;
  align-items: center;
  border-radius: 4px;
  transition: color 0.12s ease, background 0.12s ease;
}
.copy-btn:hover { color: var(--accent); background: var(--accent-soft); }

/* Code / Input Box */
.code-box {
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  border-radius: 8px;
  padding: 11px 13px;
  font-family: var(--font-mono);
  font-size: 0.77rem;
  line-height: 1.55;
  max-height: 250px;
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
  width: 82px;
  display: inline-block;
  vertical-align: middle;
  margin-left: 6px;
}
.progress > span { display: block; height: 100%; border-radius: 99px; }
.progress-low > span { background: #10b981; }
.progress-mid > span { background: #18181b; }
[data-theme="dark"] .progress-mid > span { background: #a1a1aa; }
.progress-high > span { background: #f59e0b; }

/* Pagination */
.pager {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 0.77rem;
}
.pager a, .pager span {
  padding: 4px 10px;
  border: 1px solid var(--border-color);
  border-radius: 6px;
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
  border-radius: 7px;
  background: var(--bg-subtle);
  color: var(--text-primary);
  font-size: 0.82rem;
}

/* Multi-Column Footer */
.footer {
  margin-top: 44px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-card);
  padding: 30px 0 22px;
  color: var(--text-secondary);
  font-size: 0.8rem;
}
.footer-grid {
  display: grid;
  grid-template-columns: 1.6fr 1fr 1fr 1fr;
  gap: 24px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--border-color);
}
.footer-heading {
  font-size: 0.7rem;
  font-family: var(--font-mono);
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-primary);
  margin: 0 0 10px;
}
.footer-list {
  list-style: none;
  padding: 0;
  margin: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.footer-list a { color: var(--text-secondary); }
.footer-list a:hover { color: var(--accent); }
.footer-bottom {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
  padding-top: 14px;
  font-size: 0.76rem;
}

@media (max-width: 1080px) {
  .bento-strip { grid-template-columns: 1fr 1fr; }
}
@media (max-width: 960px) {
  .bento-strip, .feed-grid, .summary-grid-3, .footer-grid { grid-template-columns: 1fr; }
  .kv-row { grid-template-columns: 1fr; gap: 4px; }
  .topbar-search { display: none; }
}
"#;

pub const INLINE_JS: &str = r##"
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
      var orig = btn.innerHTML;
      btn.innerHTML = '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="#10b981" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>';
      setTimeout(function() { btn.innerHTML = orig; }, 1200);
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
      '<div class="popover-row"><span class="muted">Transaction Fee:</span><span class="num">' + btn.dataset.fee + ' ETH</span></div>' +
      '<div class="popover-row"><span class="muted">Gas Info:</span><span class="num">' + btn.dataset.gas + '</span></div>' +
      '<div class="popover-row"><span class="muted">Nonce:</span><span class="num">' + btn.dataset.nonce + ' (Pos ' + btn.dataset.pos + ')</span></div>' +
      (btn.dataset.action ? '<div style="margin-top:8px;padding-top:6px;border-top:1px solid var(--border-color);"><div class="muted xsmall">Action</div><div>' + btn.dataset.action + '</div></div>' : '') +
      '<div style="margin-top:10px;"><a href="/tx/' + btn.dataset.hash + '">See full details →</a></div>';
    pop.style.left = Math.min(rect.right + 8, window.innerWidth - 365) + 'px';
    pop.style.top = Math.min(rect.top, window.innerHeight - 250) + 'px';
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
"##;
