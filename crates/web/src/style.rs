pub const STYLESHEET: &str = r#"
:root {
  --bg-canvas: #f3f5f9;
  --bg-card: #ffffff;
  --bg-subtle: #f8fafc;
  --bg-hover: #f1f5f9;
  --bg-hero-start: #070b14;
  --bg-hero-end: #0f172a;
  --border-color: #e2e8f0;
  --border-strong: #cbd5e1;
  --text-primary: #0f172a;
  --text-secondary: #475569;
  --text-muted: #64748b;
  --accent: #2563eb;
  --accent-hover: #1d4ed8;
  --accent-soft: rgba(37, 99, 235, 0.09);
  --accent-ring: rgba(37, 99, 235, 0.22);
  --link-color: #2563eb;
  --link-hover: #1d4ed8;
  --shadow-card: 0 1px 2px rgba(15, 23, 42, 0.04), 0 8px 24px -14px rgba(15, 23, 42, 0.1);
  --shadow-card-lg: 0 4px 6px -1px rgba(15, 23, 42, 0.05), 0 16px 32px -12px rgba(15, 23, 42, 0.12);
  --shadow-menu: 0 12px 32px -4px rgba(15, 23, 42, 0.16), 0 4px 10px -2px rgba(15, 23, 42, 0.06);
  --pill-success-bg: #ecfdf5;
  --pill-success-fg: #047857;
  --pill-success-bd: #a7f3d0;
  --pill-fail-bg: #fef2f2;
  --pill-fail-fg: #b91c1c;
  --pill-fail-bd: #fecaca;
  --pill-out-bg: #fffbeb;
  --pill-out-fg: #b45309;
  --pill-out-bd: #fde68a;
  --pill-info-bg: #eff6ff;
  --pill-info-fg: #1d4ed8;
  --pill-info-bd: #bfdbfe;
  --pill-violet-bg: #f5f3ff;
  --pill-violet-fg: #6d28d9;
  --pill-violet-bd: #ddd6fe;
  --pill-neutral-bg: #f8fafc;
  --pill-neutral-fg: #1e293b;
  --pill-neutral-bd: #e2e8f0;
  --font-sans: "Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
  --font-mono: "JetBrains Mono", ui-monospace, SFMono-Regular, "Roboto Mono", Menlo, Monaco, Consolas, monospace;
}

[data-theme="dark"] {
  --bg-canvas: #080a0f;
  --bg-card: #0e1219;
  --bg-subtle: #141923;
  --bg-hover: #19202e;
  --bg-hero-start: #04060a;
  --bg-hero-end: #0b1120;
  --border-color: #1c2432;
  --border-strong: #2b3548;
  --text-primary: #f1f5f9;
  --text-secondary: #94a3b8;
  --text-muted: #64748b;
  --accent: #3b82f6;
  --accent-hover: #60a5fa;
  --accent-soft: rgba(59, 130, 246, 0.14);
  --accent-ring: rgba(59, 130, 246, 0.32);
  --link-color: #60a5fa;
  --link-hover: #93c5fd;
  --shadow-card: 0 1px 2px rgba(0, 0, 0, 0.45), 0 12px 28px -14px rgba(0, 0, 0, 0.65);
  --shadow-card-lg: 0 8px 30px -8px rgba(0, 0, 0, 0.72);
  --shadow-menu: 0 14px 36px rgba(0, 0, 0, 0.7);
  --pill-success-bg: rgba(16, 185, 129, 0.14);
  --pill-success-fg: #34d399;
  --pill-success-bd: rgba(16, 185, 129, 0.28);
  --pill-fail-bg: rgba(239, 68, 68, 0.14);
  --pill-fail-fg: #f87171;
  --pill-fail-bd: rgba(239, 68, 68, 0.28);
  --pill-out-bg: rgba(245, 158, 11, 0.14);
  --pill-out-fg: #fbbf24;
  --pill-out-bd: rgba(245, 158, 11, 0.28);
  --pill-info-bg: rgba(59, 130, 246, 0.15);
  --pill-info-fg: #60a5fa;
  --pill-info-bd: rgba(59, 130, 246, 0.3);
  --pill-violet-bg: rgba(139, 92, 246, 0.15);
  --pill-violet-fg: #a78bfa;
  --pill-violet-bd: rgba(139, 92, 246, 0.3);
  --pill-neutral-bg: #141923;
  --pill-neutral-fg: #e2e8f0;
  --pill-neutral-bd: #252f41;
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
a:hover { color: var(--link-hover); text-decoration: none; }
.mono {
  font-family: var(--font-mono);
  font-size: 0.815rem;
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

/* Top Utility Bar */
.topbar {
  background: var(--bg-card);
  border-bottom: 1px solid var(--border-color);
  height: 40px;
  display: flex;
  align-items: center;
  font-size: 0.79rem;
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
  gap: 16px;
  color: var(--text-secondary);
  white-space: nowrap;
}
.topbar-sep {
  width: 1px;
  height: 14px;
  background: var(--border-color);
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
  gap: 6px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  border-radius: 8px;
  padding: 2px 8px;
  width: 370px;
  max-width: 38vw;
  color: var(--text-muted);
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
  font-size: 0.795rem;
  width: 100%;
  outline: none;
  padding: 4px 2px;
}
.topbar-search .kbd {
  font-size: 0.67rem;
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
  height: 56px;
  display: flex;
  align-items: center;
  position: sticky;
  top: 0;
  z-index: 40;
  backdrop-filter: blur(8px);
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
  letter-spacing: -0.03em;
}
.brand-mark {
  width: 30px;
  height: 30px;
  border-radius: 8px;
  background: linear-gradient(135deg, #0f172a 0%, #2563eb 100%);
  color: #ffffff;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 2px 8px rgba(37, 99, 235, 0.3);
}
.brand-sub {
  font-size: 0.65rem;
  font-weight: 700;
  letter-spacing: 0.06em;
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
  font-size: 0.855rem;
}
.nav-item { position: relative; }
.nav-link {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 16px 12px;
  color: var(--text-secondary);
  font-weight: 500;
}
.nav-link:hover { color: var(--text-primary); }
.nav-link.active { color: var(--accent); }
.dropdown-menu {
  display: none;
  position: absolute;
  top: 100%;
  left: 0;
  min-width: 240px;
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-top: 2px solid var(--accent);
  border-radius: 0 0 11px 11px;
  box-shadow: var(--shadow-menu);
  padding: 6px;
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
  padding: 8px 11px;
  border-radius: 7px;
  color: var(--text-primary);
  font-size: 0.825rem;
  font-weight: 450;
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
  gap: 6px;
  height: 30px;
  transition: border-color 0.12s ease, background 0.12s ease, color 0.12s ease;
}
.icon-btn:hover {
  background: var(--bg-subtle);
  border-color: var(--border-strong);
}

/* Obsidian + Electric Cobalt Hero */
.hero {
  background:
    radial-gradient(ellipse 55% 85% at 80% 5%, rgba(37, 99, 235, 0.28), transparent 62%),
    radial-gradient(ellipse 40% 60% at 12% 90%, rgba(14, 165, 233, 0.14), transparent 58%),
    linear-gradient(to right, rgba(255, 255, 255, 0.032) 1px, transparent 1px),
    linear-gradient(to bottom, rgba(255, 255, 255, 0.032) 1px, transparent 1px),
    linear-gradient(180deg, var(--bg-hero-start) 0%, var(--bg-hero-end) 100%);
  background-size: auto, auto, 32px 32px, 32px 32px, auto;
  color: #f8fafc;
  padding: 36px 0 84px;
  position: relative;
  border-bottom: 1px solid rgba(148, 163, 184, 0.14);
}
.hero-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  max-width: 820px;
  margin-bottom: 12px;
}
.hero h1 {
  margin: 0;
  font-size: 1.38rem;
  font-weight: 600;
  letter-spacing: -0.025em;
  color: #ffffff;
}
.hero-search {
  display: flex;
  align-items: center;
  max-width: 820px;
  background: #ffffff;
  border-radius: 11px;
  padding: 5px;
  box-shadow: 0 16px 36px rgba(2, 6, 23, 0.45), 0 0 0 1px rgba(255, 255, 255, 0.14);
  transition: box-shadow 0.15s ease;
}
.hero-search:focus-within {
  box-shadow: 0 16px 36px rgba(2, 6, 23, 0.45), 0 0 0 3px rgba(59, 130, 246, 0.55);
}
.hero-search select {
  border: none;
  background: transparent;
  padding: 9px 12px;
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
  padding: 10px 14px;
  font-size: 0.91rem;
  color: #0f172a;
  outline: none;
}
.hero-search .hero-kbd {
  font-size: 0.7rem;
  font-family: var(--font-mono);
  padding: 2px 7px;
  border-radius: 5px;
  background: #f1f5f9;
  border: 1px solid #e2e8f0;
  color: #64748b;
  margin-right: 6px;
}
.hero-search button {
  background: #2563eb;
  color: #ffffff;
  border: none;
  border-radius: 8px;
  padding: 9px 16px;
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
  font-size: 0.775rem;
  color: #94a3b8;
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.hero-chip {
  background: rgba(15, 23, 42, 0.65);
  border: 1px solid rgba(148, 163, 184, 0.22);
  padding: 2px 9px;
  border-radius: 99px;
  font-size: 0.725rem;
  color: #cbd5e1;
  transition: all 0.12s ease;
}
.hero-chip:hover {
  background: rgba(37, 99, 235, 0.28);
  border-color: rgba(96, 165, 250, 0.45);
  color: #ffffff;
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
  letter-spacing: -0.015em;
}
.card-body { padding: 16px; }
.card-footer {
  padding: 11px 16px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-subtle);
  border-bottom-left-radius: 12px;
  border-bottom-right-radius: 12px;
  text-align: center;
  font-size: 0.73rem;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.card-footer a { color: var(--text-secondary); }
.card-footer a:hover { color: var(--accent); }

/* Homepage 4-cell Overview Bar */
.overview-card {
  margin-top: -54px;
  position: relative;
  z-index: 2;
  display: grid;
  grid-template-columns: 1fr 1fr 1.18fr;
  box-shadow: var(--shadow-card-lg);
  font-variant-numeric: tabular-nums;
}
.overview-col {
  padding: 18px 22px;
  border-right: 1px solid var(--border-color);
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 15px;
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
  width: 36px;
  height: 36px;
  border-radius: 9px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  color: var(--accent);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.stat-icon-emerald { color: #10b981; }
.stat-icon-violet { color: #7c3aed; }
.stat-icon-sky { color: #0284c7; }
.stat-divider {
  border-top: 1px solid var(--border-color);
  padding-top: 15px;
}
.stat-label {
  font-size: 0.69rem;
  font-weight: 600;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.06em;
  margin-bottom: 2px;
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
  gap: 18px;
  margin-top: 20px;
}
.feed-row {
  display: grid;
  grid-template-columns: 42px 1.08fr 1.55fr auto;
  align-items: center;
  gap: 12px;
  padding: 12px 16px;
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
  border-radius: 10px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-secondary);
}
.feed-icon-block { color: var(--accent); background: var(--accent-soft); border-color: transparent; }

/* 3-col Address / Token Summary Grid */
.summary-grid-3 {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 16px;
  margin-bottom: 18px;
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
  font-weight: 600;
  letter-spacing: -0.025em;
  display: flex;
  align-items: center;
  gap: 9px;
}
.addr-avatar {
  width: 28px;
  height: 28px;
  border-radius: 50%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-family: var(--font-mono);
  font-size: 0.72rem;
  font-weight: 700;
  color: #ffffff;
  flex-shrink: 0;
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
  padding: 6px 13px;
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
  box-shadow: 0 2px 6px var(--accent-ring);
}

/* Highlighted Tx Action Banner */
.action-banner {
  background: var(--accent-soft);
  border: 1px solid rgba(37, 99, 235, 0.22);
  border-radius: 9px;
  padding: 10px 14px;
  display: flex;
  align-items: center;
  gap: 10px;
  font-weight: 500;
  color: var(--text-primary);
}

/* Key-Value Detail Grid */
.kv-list { padding: 8px 20px; }
.kv-row {
  display: grid;
  grid-template-columns: 270px 1fr;
  gap: 12px;
  padding: 10px 0;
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
  gap: 7px;
  font-weight: 500;
}
.q-help {
  width: 15px;
  height: 15px;
  border-radius: 50%;
  border: 1px solid var(--border-strong);
  color: var(--text-muted);
  font-size: 0.65rem;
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
  font-size: 0.835rem;
  font-variant-numeric: tabular-nums;
}
table.data-table th {
  text-align: left;
  padding: 10px 13px;
  border-bottom: 1px solid var(--border-color);
  color: var(--text-muted);
  font-weight: 600;
  font-size: 0.725rem;
  text-transform: uppercase;
  letter-spacing: 0.05em;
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
  border-radius: 7px;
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
  border-radius: 11px;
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
  font-size: 0.715rem;
  padding: 3px 8px;
  font-family: var(--font-mono);
}
.pill-dir {
  min-width: 44px;
  justify-content: center;
  font-weight: 700;
  font-size: 0.675rem;
  letter-spacing: 0.04em;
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
  font-size: 0.775rem;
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
  width: 84px;
  display: inline-block;
  vertical-align: middle;
  margin-left: 6px;
}
.progress > span { display: block; height: 100%; border-radius: 99px; }
.progress-low > span { background: #10b981; }
.progress-mid > span { background: #2563eb; }
.progress-high > span { background: #f59e0b; }

/* Pagination */
.pager {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 0.78rem;
}
.pager a, .pager span {
  padding: 5px 10px;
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

/* Multi-Column Footer */
.footer {
  margin-top: 48px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-card);
  padding: 32px 0 24px;
  color: var(--text-secondary);
  font-size: 0.81rem;
}
.footer-grid {
  display: grid;
  grid-template-columns: 1.6fr 1fr 1fr 1fr;
  gap: 24px;
  padding-bottom: 22px;
  border-bottom: 1px solid var(--border-color);
}
.footer-heading {
  font-size: 0.72rem;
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
  padding-top: 16px;
  font-size: 0.775rem;
}

@media (max-width: 960px) {
  .overview-card, .feed-grid, .summary-grid-3, .footer-grid { grid-template-columns: 1fr; }
  .overview-col { border-right: none; border-bottom: 1px solid var(--border-color); }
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
