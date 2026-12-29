pub const STYLESHEET: &str = r#"
:root {
  --bg-canvas: #f5f2eb;
  --bg-card: #fffefb;
  --bg-card-header: #f8f5ee;
  --bg-subtle: #f1ece2;
  --bg-hover: #f5f0e6;
  --topbar-bg: #161412;
  --topbar-fg: #e7e2d9;
  --topbar-muted: #a8a29e;
  --topbar-border: #2a2622;
  --border-color: #dfd8cc;
  --border-strong: #c8bfb0;
  --text-primary: #14120f;
  --text-secondary: #57524a;
  --text-muted: #78716c;
  --ink: #14120f;
  --ink-hover: #292524;
  --accent: #d9480f;
  --accent-hover: #b83706;
  --accent-soft: rgba(217, 72, 15, 0.09);
  --accent-ring: rgba(217, 72, 15, 0.24);
  --link-color: #c2410c;
  --link-hover: #9a3412;
  --shadow-card: 0 1px 0 rgba(20, 18, 15, 0.06), 0 8px 20px -14px rgba(20, 18, 15, 0.14);
  --shadow-menu: 0 12px 30px -4px rgba(20, 18, 15, 0.16), 0 2px 6px rgba(20, 18, 15, 0.08);
  --pill-success-bg: #ecfdf5;
  --pill-success-fg: #047857;
  --pill-success-bd: #a7f3d0;
  --pill-fail-bg: #fef2f2;
  --pill-fail-fg: #b91c1c;
  --pill-fail-bd: #fecaca;
  --pill-out-bg: #fff7ed;
  --pill-out-fg: #c2410c;
  --pill-out-bd: #fed7aa;
  --pill-info-bg: #f1ece2;
  --pill-info-fg: #1c1917;
  --pill-info-bd: #d6cec0;
  --pill-violet-bg: #f5f3ff;
  --pill-violet-fg: #6d28d9;
  --pill-violet-bd: #ddd6fe;
  --pill-neutral-bg: #f4f0e8;
  --pill-neutral-fg: #292524;
  --pill-neutral-bd: #dfd8cc;
  --font-display: "Space Grotesk", "Inter", -apple-system, BlinkMacSystemFont, sans-serif;
  --font-sans: "Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
  --font-mono: "JetBrains Mono", ui-monospace, SFMono-Regular, "Roboto Mono", Menlo, Monaco, Consolas, monospace;
}

[data-theme="dark"] {
  --bg-canvas: #11100e;
  --bg-card: #181614;
  --bg-card-header: #1e1b18;
  --bg-subtle: #221f1c;
  --bg-hover: #26221e;
  --topbar-bg: #0b0a09;
  --topbar-fg: #f5f2eb;
  --topbar-muted: #9c958c;
  --topbar-border: #24211e;
  --border-color: #2c2824;
  --border-strong: #423c36;
  --text-primary: #f5f2eb;
  --text-secondary: #b5aea4;
  --text-muted: #8a837a;
  --ink: #f5f2eb;
  --ink-hover: #e7e2d9;
  --accent: #f97316;
  --accent-hover: #fb923c;
  --accent-soft: rgba(249, 115, 22, 0.14);
  --accent-ring: rgba(249, 115, 22, 0.3);
  --link-color: #fb923c;
  --link-hover: #fdba74;
  --shadow-card: 0 1px 0 rgba(0, 0, 0, 0.5), 0 10px 24px -14px rgba(0, 0, 0, 0.65);
  --shadow-menu: 0 14px 36px rgba(0, 0, 0, 0.78);
  --pill-success-bg: rgba(16, 185, 129, 0.14);
  --pill-success-fg: #34d399;
  --pill-success-bd: rgba(16, 185, 129, 0.3);
  --pill-fail-bg: rgba(239, 68, 68, 0.14);
  --pill-fail-fg: #f87171;
  --pill-fail-bd: rgba(239, 68, 68, 0.3);
  --pill-out-bg: rgba(249, 115, 22, 0.15);
  --pill-out-fg: #fb923c;
  --pill-out-bd: rgba(249, 115, 22, 0.32);
  --pill-info-bg: #221f1c;
  --pill-info-fg: #e7e2d9;
  --pill-info-bd: #3d3731;
  --pill-violet-bg: rgba(168, 85, 247, 0.14);
  --pill-violet-fg: #c084fc;
  --pill-violet-bd: rgba(168, 85, 247, 0.3);
  --pill-neutral-bg: #221f1c;
  --pill-neutral-fg: #e7e2d9;
  --pill-neutral-bd: #332e29;
}

* { box-sizing: border-box; }
html, body {
  margin: 0;
  padding: 0;
  background: var(--bg-canvas);
  color: var(--text-primary);
  font-family: var(--font-sans);
  font-size: 14px;
  line-height: 1.52;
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
  padding: 0 22px;
}

/* Live emerald pulse dot */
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

/* High-Contrast Stark Obsidian Top Telemetry Bar */
.topbar {
  background: var(--topbar-bg);
  color: var(--topbar-fg);
  border-bottom: 1px solid var(--topbar-border);
  height: 38px;
  display: flex;
  align-items: center;
  font-size: 0.775rem;
  font-variant-numeric: tabular-nums;
}
.topbar a { color: #fb923c; }
.topbar a:hover { color: #fdba74; }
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
  color: var(--topbar-muted);
  white-space: nowrap;
}
.topbar-metrics strong { color: var(--topbar-fg); }
.topbar-sep {
  width: 1px;
  height: 12px;
  background: var(--topbar-border);
}
.topbar-metrics .up { color: #34d399; font-weight: 600; }
.topbar-metrics .down { color: #f87171; font-weight: 600; }
.topbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
.topbar-search {
  display: flex;
  align-items: center;
  gap: 6px;
  background: rgba(255, 255, 255, 0.07);
  border: 1px solid var(--topbar-border);
  border-radius: 7px;
  padding: 1px 8px;
  width: 360px;
  max-width: 38vw;
  color: var(--topbar-muted);
  transition: border-color 0.14s ease, background 0.14s ease;
}
.topbar-search:focus-within {
  border-color: #f97316;
  background: rgba(255, 255, 255, 0.11);
}
.topbar-search input {
  border: none;
  background: transparent;
  color: var(--topbar-fg);
  font-size: 0.78rem;
  width: 100%;
  outline: none;
  padding: 3px 2px;
}
.topbar-search input::placeholder { color: var(--topbar-muted); }
.topbar-search .kbd {
  font-size: 0.65rem;
  font-family: var(--font-mono);
  padding: 0 5px;
  border-radius: 4px;
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid var(--topbar-border);
  color: var(--topbar-muted);
}
.topbar .icon-btn {
  background: rgba(255, 255, 255, 0.07);
  border-color: var(--topbar-border);
  color: var(--topbar-fg);
}
.topbar .icon-btn:hover {
  background: rgba(255, 255, 255, 0.13);
  border-color: #57524a;
}

/* Crisp Warm Ivory Sticky Navbar */
.navbar {
  background: var(--bg-card);
  border-bottom: 1px solid var(--border-color);
  height: 58px;
  display: flex;
  align-items: center;
  position: sticky;
  top: 0;
  z-index: 40;
  box-shadow: 0 1px 0 rgba(20, 18, 15, 0.04);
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
  font-family: var(--font-display);
  font-weight: 700;
  font-size: 1.2rem;
  color: var(--text-primary);
  letter-spacing: -0.03em;
}
.brand-mark {
  width: 30px;
  height: 30px;
  border-radius: 7px;
  background: var(--accent);
  color: #ffffff;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 2px 6px rgba(217, 72, 15, 0.28);
}
.brand-sub {
  font-size: 0.64rem;
  font-family: var(--font-mono);
  font-weight: 700;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  padding: 2px 6px;
  border-radius: 4px;
  border: 1px solid var(--border-strong);
  background: var(--bg-subtle);
  color: var(--text-secondary);
}
.nav-links {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 0.86rem;
}
.nav-item { position: relative; }
.nav-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 17px 12px;
  color: var(--text-secondary);
  font-weight: 500;
}
.nav-link:hover { color: var(--text-primary); }
.nav-link.active {
  color: var(--text-primary);
  font-weight: 700;
  box-shadow: inset 0 -2px 0 var(--accent);
}
.dropdown-menu {
  display: none;
  position: absolute;
  top: 100%;
  left: 0;
  min-width: 240px;
  background: var(--bg-card);
  border: 1px solid var(--border-strong);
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
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 11px;
  border-radius: 6px;
  color: var(--text-primary);
  font-size: 0.83rem;
  font-weight: 500;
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
  border: 1px solid var(--border-strong);
  color: var(--text-primary);
  border-radius: 7px;
  padding: 4px 10px;
  font-size: 0.77rem;
  font-weight: 600;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 29px;
  transition: border-color 0.12s ease, background 0.12s ease;
}
.icon-btn:hover {
  background: var(--bg-subtle);
  border-color: var(--ink);
}

/* Warm Editorial Command Header (High-Contrast Typography & Paper Grid) */
.cmd-header {
  background:
    radial-gradient(rgba(168, 162, 158, 0.35) 0.85px, transparent 0.85px),
    var(--bg-card);
  background-size: 22px 22px, auto;
  border-bottom: 1px solid var(--border-color);
  padding: 30px 0 26px;
}
.cmd-top {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
  margin-bottom: 16px;
}
.cmd-title {
  margin: 0 0 3px;
  font-family: var(--font-display);
  font-size: 1.7rem;
  font-weight: 700;
  letter-spacing: -0.035em;
  line-height: 1.15;
  color: var(--text-primary);
}
.cmd-subtitle {
  font-size: 0.86rem;
  color: var(--text-secondary);
}
.cmd-search {
  display: flex;
  align-items: center;
  background: var(--bg-card);
  border: 1.5px solid var(--ink);
  border-radius: 10px;
  padding: 5px;
  box-shadow: 0 4px 14px -4px rgba(20, 18, 15, 0.1);
  transition: border-color 0.14s ease, box-shadow 0.14s ease;
}
.cmd-search:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft), 0 6px 18px -4px rgba(217, 72, 15, 0.14);
}
.cmd-search select {
  border: none;
  background: transparent;
  padding: 9px 12px;
  color: var(--text-primary);
  font-size: 0.84rem;
  font-weight: 600;
  border-right: 1px solid var(--border-color);
  outline: none;
  cursor: pointer;
}
.cmd-search input {
  flex: 1;
  border: none;
  background: transparent;
  padding: 10px 14px;
  font-size: 0.92rem;
  color: var(--text-primary);
  outline: none;
}
.cmd-kbd {
  font-size: 0.7rem;
  font-family: var(--font-mono);
  font-weight: 600;
  padding: 2px 7px;
  border-radius: 5px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-strong);
  color: var(--text-secondary);
  margin-right: 6px;
}
.cmd-search button {
  background: var(--ink);
  color: var(--bg-card);
  border: none;
  border-radius: 7px;
  padding: 9px 18px;
  font-family: var(--font-display);
  font-size: 0.85rem;
  font-weight: 700;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  transition: background 0.12s ease;
}
.cmd-search button:hover { background: var(--accent); color: #ffffff; }
.cmd-chips {
  margin-top: 13px;
  font-size: 0.77rem;
  color: var(--text-muted);
  display: flex;
  align-items: center;
  gap: 7px;
  flex-wrap: wrap;
}
.hero-chip {
  background: var(--bg-card);
  border: 1px solid var(--border-strong);
  padding: 3px 10px;
  border-radius: 99px;
  font-size: 0.74rem;
  font-weight: 600;
  color: var(--text-primary);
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
  gap: 14px;
  margin-top: 20px;
  font-variant-numeric: tabular-nums;
}
.bento-cell {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-top: 2px solid var(--border-strong);
  border-radius: 10px;
  padding: 16px 18px;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 10px;
  box-shadow: var(--shadow-card);
  transition: border-top-color 0.14s ease;
}
.bento-cell:hover { border-top-color: var(--accent); }
.bento-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.bento-big {
  font-family: var(--font-display);
  font-size: 1.4rem;
  font-weight: 700;
  letter-spacing: -0.03em;
  line-height: 1.15;
  color: var(--text-primary);
}
.bento-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding-top: 9px;
  border-top: 1px solid var(--border-color);
  font-size: 0.79rem;
  color: var(--text-secondary);
}

/* Cards & Grids (Contrasted Warm Headers) */
.card {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-radius: 10px;
  box-shadow: var(--shadow-card);
  overflow: hidden;
}
.card-header {
  padding: 13px 18px;
  background: var(--bg-card-header);
  border-bottom: 1px solid var(--border-color);
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-family: var(--font-display);
  font-weight: 700;
  font-size: 0.94rem;
  letter-spacing: -0.015em;
  color: var(--text-primary);
}
.card-body { padding: 18px; }
.card-footer {
  padding: 11px 18px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-card-header);
  text-align: center;
  font-size: 0.73rem;
  font-family: var(--font-mono);
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.card-footer a { color: var(--text-primary); }
.card-footer a:hover { color: var(--accent); }

.stat-label {
  font-size: 0.69rem;
  font-family: var(--font-mono);
  font-weight: 700;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.06em;
}
.stat-value {
  font-family: var(--font-display);
  font-size: 1.02rem;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.02em;
}

/* 2-col Homepage Feeds */
.feed-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 18px;
  margin-top: 18px;
}
.feed-row {
  display: grid;
  grid-template-columns: 38px 1.08fr 1.58fr auto;
  align-items: center;
  gap: 12px;
  padding: 12px 18px;
  border-bottom: 1px solid var(--border-color);
  font-size: 0.84rem;
  font-variant-numeric: tabular-nums;
  transition: background 0.1s ease;
}
.feed-row:hover { background: var(--bg-hover); }
.feed-row:last-child { border-bottom: none; }
.feed-eth-pill {
  min-width: 104px;
  justify-content: flex-end;
  font-family: var(--font-mono);
}
.addr-ink {
  color: var(--text-primary);
  font-weight: 500;
}
.addr-ink:hover {
  color: var(--accent);
}
.entity-chip {
  display: inline-flex;
  align-items: center;
  padding: 1px 7px;
  border-radius: 5px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-strong);
  color: var(--text-primary);
  font-weight: 600;
  font-size: 0.77rem;
}
.entity-chip:hover {
  border-color: var(--accent);
  color: var(--accent);
  text-decoration: none;
}
.warning-banner {
  background: var(--pill-fail-bg);
  border: 1px solid var(--pill-fail-bd);
  border-left: 4px solid #dc2626;
  border-radius: 8px;
  padding: 10px 14px;
  margin-bottom: 16px;
  color: var(--pill-fail-fg);
  font-size: 0.84rem;
  font-weight: 600;
}
.fn-card {
  border: 1px solid var(--border-color);
  border-radius: 8px;
  margin-bottom: 10px;
  background: var(--bg-card);
  overflow: hidden;
}
.fn-card summary {
  padding: 10px 14px;
  background: var(--bg-card-header);
  cursor: pointer;
  font-family: var(--font-mono);
  font-size: 0.82rem;
  font-weight: 600;
  list-style: none;
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.fn-card-body {
  padding: 12px 14px;
  border-top: 1px solid var(--border-color);
}
.fn-input {
  width: 100%;
  padding: 7px 10px;
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  background: var(--bg-subtle);
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: 0.8rem;
  margin-top: 4px;
}
.fn-btn {
  background: var(--ink);
  color: var(--bg-card);
  border: none;
  border-radius: 6px;
  padding: 6px 14px;
  font-size: 0.79rem;
  font-weight: 600;
  cursor: pointer;
  margin-top: 10px;
}
.fn-btn:hover { background: var(--accent); color: #ffffff; }
.fn-result {
  margin-top: 10px;
  padding: 8px 10px;
  border-radius: 6px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-color);
  font-family: var(--font-mono);
  font-size: 0.78rem;
  white-space: pre-wrap;
  word-break: break-all;
  display: none;
}
.feed-icon {
  width: 38px;
  height: 38px;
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
  border-color: rgba(217, 72, 15, 0.24);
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
  padding: 22px 0 15px;
  border-bottom: 1px solid var(--border-color);
  margin-bottom: 18px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.page-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.32rem;
  font-weight: 700;
  letter-spacing: -0.03em;
  display: flex;
  align-items: center;
  gap: 10px;
}
.addr-avatar {
  width: 28px;
  height: 28px;
  border-radius: 7px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-family: var(--font-mono);
  font-size: 0.72rem;
  font-weight: 700;
  color: #ffffff;
  flex-shrink: 0;
}

/* Tabs (Bold Ink Active State) */
.tabs {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-bottom: 14px;
  flex-wrap: wrap;
}
.tab {
  padding: 7px 14px;
  border-radius: 8px;
  font-size: 0.83rem;
  font-weight: 600;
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
  border: 1px solid rgba(217, 72, 15, 0.25);
  border-left: 3px solid var(--accent);
  border-radius: 8px;
  padding: 10px 14px;
  display: flex;
  align-items: center;
  gap: 9px;
  font-weight: 600;
  color: var(--text-primary);
}

/* Key-Value Detail Grid */
.kv-list { padding: 10px 22px; }
.kv-row {
  display: grid;
  grid-template-columns: 270px 1fr;
  gap: 12px;
  padding: 10px 0;
  align-items: baseline;
  font-size: 0.87rem;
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
  font-weight: 600;
}
.q-help {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  border: 1px solid var(--border-strong);
  color: var(--text-muted);
  font-size: 0.65rem;
  font-weight: 700;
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
  font-variant-numeric: tabular-nums;
}
table.data-table th {
  text-align: left;
  padding: 10px 14px;
  border-bottom: 1.5px solid var(--border-strong);
  color: var(--text-secondary);
  font-family: var(--font-mono);
  font-weight: 700;
  font-size: 0.7rem;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  white-space: nowrap;
  background: var(--bg-card-header);
}
table.data-table td {
  padding: 10px 14px;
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
  border: 1px solid var(--border-strong);
  color: var(--text-secondary);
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
  border-top: 2px solid var(--accent);
  border-radius: 10px;
  box-shadow: var(--shadow-menu);
  padding: 15px 16px;
  font-size: 0.81rem;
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
  font-size: 0.725rem;
  font-weight: 600;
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
  border: 1px solid rgba(217, 72, 15, 0.28);
  border-radius: 5px;
  padding: 2px 8px;
  font-size: 0.77rem;
  font-weight: 600;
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
  padding: 11px 14px;
  font-family: var(--font-mono);
  font-size: 0.775rem;
  line-height: 1.58;
  max-height: 250px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-all;
}

/* Progress Bar */
.progress {
  height: 6px;
  background: var(--border-color);
  border-radius: 99px;
  overflow: hidden;
  width: 82px;
  display: inline-block;
  vertical-align: middle;
  margin-left: 6px;
}
.progress > span { display: block; height: 100%; border-radius: 99px; }
.progress-low > span { background: #059669; }
.progress-mid > span { background: #14120f; }
[data-theme="dark"] .progress-mid > span { background: #a8a29e; }
.progress-high > span { background: #d9480f; }

/* Pagination */
.pager {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 0.78rem;
}
.pager a, .pager span {
  padding: 5px 10px;
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  background: var(--bg-card);
  color: var(--text-primary);
  font-weight: 600;
}
.pager a:hover { background: var(--bg-subtle); border-color: var(--accent); color: var(--accent); }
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
  border: 1px solid var(--border-strong);
  border-radius: 7px;
  background: var(--bg-subtle);
  color: var(--text-primary);
  font-size: 0.82rem;
  font-weight: 500;
}

/* Multi-Column Footer */
.footer {
  margin-top: 48px;
  border-top: 1px solid var(--border-strong);
  background: var(--bg-card);
  padding: 34px 0 24px;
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
  font-size: 0.71rem;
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
  padding-top: 16px;
  font-size: 0.76rem;
}

/* Solidity Syntax Highlighting (Warm Editorial Light + Dark) */
.code-box-syn { padding: 8px 0; white-space: pre; }
.code-lines { display: table; width: 100%; font-family: var(--font-mono); font-size: 0.78rem; line-height: 1.55; }
.code-line { display: table-row; }
.code-line:hover { background: var(--accent-soft); }
.code-line .ln {
  display: table-cell;
  width: 44px;
  padding: 0 12px 0 8px;
  text-align: right;
  color: var(--text-muted);
  user-select: none;
  border-right: 1px solid var(--border-color);
}
.code-line .lc { display: table-cell; padding: 0 12px; }
.syn-kw { color: #b91c1c; font-weight: 600; }
.syn-ty { color: #0f766e; font-weight: 600; }
.syn-str { color: #b45309; }
.syn-num { color: #7c3aed; }
.syn-cm { color: var(--text-muted); font-style: italic; }
[data-theme="dark"] .syn-kw { color: #fb923c; }
[data-theme="dark"] .syn-ty { color: #34d399; }
[data-theme="dark"] .syn-str { color: #fcd34d; }
[data-theme="dark"] .syn-num { color: #c4b5fd; }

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
  // Escapes every string in a value from the API. Names, symbols and revert reasons come from
  // contracts, so anyone can put markup into them.
  function escapeHtml(value) {
    if (typeof value === 'string') {
      return value.replace(/[&<>"']/g, function(c) { return '&#' + c.charCodeAt(0) + ';'; });
    }
    if (Array.isArray(value)) return value.map(escapeHtml);
    if (value && typeof value === 'object') {
      var out = {};
      Object.keys(value).forEach(function(key) { out[key] = escapeHtml(value[key]); });
      return out;
    }
    return value;
  }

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
    var data = escapeHtml(Object.assign({}, btn.dataset));
    pop.innerHTML =
      '<div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">' +
        '<strong>Transaction Preview</strong>' +
        '<button type="button" class="copy-btn" onclick="closeTxPreview()">✕</button>' +
      '</div>' +
      '<div class="popover-row"><span class="muted">Status:</span><strong>' + data.status + '</strong></div>' +
      '<div class="popover-row"><span class="muted">Method:</span><span class="pill">' + data.method + '</span></div>' +
      '<div class="popover-row"><span class="muted">Transaction Fee:</span><span class="num">' + data.fee + ' ETH</span></div>' +
      '<div class="popover-row"><span class="muted">Gas Info:</span><span class="num">' + data.gas + '</span></div>' +
      '<div class="popover-row"><span class="muted">Nonce:</span><span class="num">' + data.nonce + ' (Pos ' + data.pos + ')</span></div>' +
      (data.action ? '<div style="margin-top:8px;padding-top:6px;border-top:1px solid var(--border-color);"><div class="muted xsmall">Action</div><div>' + data.action + '</div></div>' : '') +
      '<div style="margin-top:10px;"><a href="/tx/' + data.hash + '">See full details →</a></div>';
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

  // Interactive Read Contract query
  window.queryContractFn = async function(form) {
    var out = form.querySelector('.fn-result');
    out.style.display = 'block';
    out.textContent = 'Querying ethrex...';
    var args = [];
    form.querySelectorAll('input[data-arg]').forEach(function(inp) { args.push(inp.value); });
    try {
      var res = await fetch('/api/v1/contract/' + form.dataset.target + '/read', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          abi_address: form.dataset.abi,
          signature: form.dataset.sig,
          args: args
        })
      });
      var data = await res.json();
      if (!data.ok) {
        out.textContent = 'Error: ' + (data.error || 'call reverted');
      } else if (data.outputs && data.outputs.length) {
        out.textContent = data.outputs.map(function(o) {
          return (o.name || ('out' + o.index)) + ' (' + o.ty + '): ' + o.value;
        }).join('\n');
      } else {
        out.textContent = 'Raw: ' + data.raw;
      }
    } catch(err) {
      out.textContent = 'Network error: ' + err;
    }
    return false;
  };

  // EIP-6963 / window.ethereum Wallet Connect + Interactive Write Contract
  var connectedAccount = null;

  // Exact, because a number would round the last digits of what is sent.
  function parseEther(text) {
    var parts = /^(\d*)(?:\.(\d{0,18}))?$/.exec(text);
    if (!parts || !(parts[1] || parts[2])) return null;
    return BigInt((parts[1] || '0') + (parts[2] || '').padEnd(18, '0'));
  }

  window.connectWallet = async function() {
    var statusEl = document.getElementById('wallet-status');
    if (!window.ethereum) {
      if (statusEl) statusEl.textContent = 'No browser wallet detected (install Rabby or MetaMask)';
      return;
    }
    try {
      var accts = await window.ethereum.request({ method: 'eth_requestAccounts' });
      connectedAccount = accts && accts[0] ? accts[0] : null;
      if (statusEl && connectedAccount) {
        statusEl.textContent = 'Connected: ' + connectedAccount.slice(0, 8) + '...' + connectedAccount.slice(-6);
        statusEl.className = 'pill pill-success';
      }
    } catch(err) {
      if (statusEl) statusEl.textContent = 'Wallet rejected: ' + (err.message || err);
    }
  };

  // The account to send from, as the wallet has it right now. Throws if the wallet is on another
  // network than this explorer, or if `owner` is given and another account is selected.
  async function walletAccount(owner) {
    if (!window.ethereum) throw new Error('No browser wallet found (install Rabby or MetaMask).');
    var here = document.body.dataset.chainId;
    if (!here || here === '0') throw new Error('The explorer does not know yet which network it shows.');
    var accounts = await window.ethereum.request({ method: 'eth_requestAccounts' });
    var chain = await window.ethereum.request({ method: 'eth_chainId' });
    if (BigInt(chain) !== BigInt(here)) {
      throw new Error('The wallet is on chain ' + BigInt(chain) + ', but this explorer shows chain ' + here + '. Switch the network of the wallet first.');
    }
    var account = accounts && accounts[0];
    if (!account) throw new Error('Connect a wallet first.');
    if (owner && account.toLowerCase() !== owner.toLowerCase()) {
      throw new Error('These are approvals of ' + owner + ', but the wallet uses ' + account + '. Select that account first.');
    }
    connectedAccount = account;
    return account;
  }

  window.writeContractFn = async function(form) {
    var out = form.querySelector('.fn-result');
    out.style.display = 'block';
    out.textContent = 'Encoding calldata...';
    var args = [];
    form.querySelectorAll('input[data-arg]').forEach(function(inp) { args.push(inp.value); });
    var valueEth = form.querySelector('input[data-payable]') ? form.querySelector('input[data-payable]').value : '';
    try {
      var res = await fetch('/api/v1/contract/' + form.dataset.target + '/encode', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          abi_address: form.dataset.abi,
          signature: form.dataset.sig,
          args: args
        })
      });
      var enc = await res.json();
      if (!enc.ok) { out.textContent = 'Encode error: ' + enc.error; return false; }
      var txParams = { from: await walletAccount(), to: enc.to, data: enc.data };
      if (valueEth.trim()) {
        var wei = parseEther(valueEth.trim());
        if (wei === null) { out.textContent = 'Not an amount of ETH: ' + valueEth; return false; }
        if (wei > 0n) txParams.value = '0x' + wei.toString(16);
      }
      out.textContent = 'Waiting for wallet signature...';
      var txHash = await window.ethereum.request({ method: 'eth_sendTransaction', params: [txParams] });
      out.innerHTML = 'Submitted: <a href="/tx/' + escapeHtml(txHash) + '">' + escapeHtml(txHash) + '</a>';
    } catch(err) {
      out.textContent = 'Wallet error: ' + (err.message || err);
    }
    return false;
  };

  window.runSimulation = async function(form) {
    var out = document.getElementById('sim-output');
    var lat = document.getElementById('sim-latency');
    if (out) out.innerHTML = '<p class="muted small">Executing simulation against ethrex...</p>';
    try {
      var res = await fetch('/api/v1/simulate', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          from: form.from.value,
          to: form.to.value,
          value_wei: form.value_wei.value,
          data: form.data.value,
          block_tag: form.block_tag.value
        })
      });
      var raw = await res.json();
      var d = escapeHtml(raw);
      if (lat) lat.textContent = d.elapsed_ms + ' ms';
      var badge = d.ok
        ? '<span class="pill pill-success">✓ Success</span>'
        : '<span class="pill pill-fail">✕ ' + ({ reverted: 'Reverted', halted: 'Halted' }[d.outcome] || 'Not executed') + '</span>';
      var html = '<div style="display:flex;gap:8px;align-items:center;margin-bottom:12px;">' + badge +
        (d.gas_estimate ? '<span class="pill">Gas Estimate: ' + d.gas_estimate.toLocaleString() + '</span>' : '') + '</div>';
      if (d.decoded_revert) {
        html += '<div class="warning-banner" style="margin-bottom:10px;">' + 'Revert: ' + d.decoded_revert + '</div>';
      } else if (d.error) {
        html += '<div class="warning-banner" style="margin-bottom:10px;">' + d.error + '</div>';
      }
      html += '<div class="stat-label" style="margin-bottom:4px;">Return Data</div><div class="code-box">' + d.return_data + '</div>';
      if (d.trace) {
        html += '<div class="stat-label" style="margin:12px 0 4px;">Call Trace</div><div class="code-box">' + escapeHtml(JSON.stringify(raw.trace, null, 2)) + '</div>';
      }
      if (out) out.innerHTML = html;
    } catch(err) {
      if (out) out.innerHTML = '<div class="warning-banner">Simulation request failed: ' + escapeHtml(String(err)) + '</div>';
    }
    return false;
  };

  window.submitVerifyContract = async function(form) {
    var out = document.getElementById('verify-output');
    if (out) out.innerHTML = '<p class="muted small">Compiling with solc and verifying bytecode against ethrex...</p>';
    try {
      var body = new URLSearchParams();
      body.set('module', 'contract');
      body.set('action', 'verifysourcecode');
      body.set('contractaddress', form.contractaddress.value.trim());
      body.set('contractname', form.contractname.value.trim());
      body.set('codeformat', form.codeformat.value);
      body.set('optimizationUsed', form.optimizationUsed.value);
      body.set('runs', form.runs.value || '200');
      body.set('evmversion', form.evmversion.value.trim());
      body.set('sourceCode', form.sourceCode.value);
      var res = await fetch('/v2/api', {
        method: 'POST',
        headers: { 'content-type': 'application/x-www-form-urlencoded' },
        body: body.toString()
      });
      var d = escapeHtml(await res.json());
      if (d.status === '1') {
        var addr = escapeHtml(form.contractaddress.value.trim());
        out.innerHTML = '<div class="action-banner"><strong>✓ Verified!</strong> GUID: <code>' + d.result +
          '</code> — <a href="/address/' + addr + '?tab=code">View Verified Contract →</a></div>';
      } else {
        out.innerHTML = '<div class="warning-banner">Verification failed: ' + d.result + '</div>';
      }
    } catch(err) {
      out.innerHTML = '<div class="warning-banner">Request error: ' + escapeHtml(String(err)) + '</div>';
    }
    return false;
  };

  // Broadcast Signed Raw Transaction (/pushTx)
  window.broadcastRawTx = async function(form) {
    var out = document.getElementById('pushtx-output');
    if (out) out.innerHTML = '<p class="muted small">Broadcasting raw transaction to ethrex...</p>';
    try {
      var res = await fetch('/api/v1/tx/broadcast', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ raw_tx: form.raw_tx.value.trim() })
      });
      var d = escapeHtml(await res.json());
      if (d.ok) {
        out.innerHTML = '<div class="action-banner"><strong>✓ Broadcasted!</strong> Tx Hash: <a class="mono" href="/tx/' + d.tx_hash + '">' + d.tx_hash + '</a></div>';
      } else {
        out.innerHTML = '<div class="warning-banner">Broadcast failed: ' + d.error + '</div>';
      }
    } catch(err) {
      out.innerHTML = '<div class="warning-banner">Network error: ' + escapeHtml(String(err)) + '</div>';
    }
    return false;
  };

  // EVM Bytecode-to-Opcode Disassembler (/opcode-tool)
  window.runDisassemble = async function(form) {
    var out = document.getElementById('opcode-output');
    if (out) out.innerHTML = '<p class="muted small">Disassembling EVM bytecode...</p>';
    try {
      var res = await fetch('/api/v1/disassemble', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          address: form.address ? form.address.value.trim() : '',
          bytecode: form.bytecode ? form.bytecode.value.trim() : ''
        })
      });
      var d = escapeHtml(await res.json());
      if (!d.ok) {
        out.innerHTML = '<div class="warning-banner">' + d.error + '</div>';
        return false;
      }
      var lines = d.ops.slice(0, 2000).map(function(op) {
        var off = op.offset.toString(16).padStart(4, '0');
        return '[' + off + '] ' + op.mnemonic + (op.immediate ? ' ' + op.immediate : '');
      }).join('\n');
      out.innerHTML =
        '<div style="margin-bottom:8px;display:flex;gap:8px;">' +
          '<span class="pill pill-success">' + d.byte_len + ' bytes</span>' +
          '<span class="pill">' + d.op_count + ' opcodes</span>' +
        '</div>' +
        '<div class="code-box" style="max-height:520px;">' + lines + '</div>';
    } catch(err) {
      out.innerHTML = '<div class="warning-banner">Request error: ' + escapeHtml(String(err)) + '</div>';
    }
    return false;
  };

  // Token Approvals Checker & 1-Click Revoker (/tokenapprovalchecker)
  window.checkApprovals = async function(form) {
    var addr = form.address.value.trim();
    var out = document.getElementById('approvals-output');
    if (!addr) return false;
    if (out) out.innerHTML = '<p class="muted small">Scanning Approval logs and verifying live on-chain allowances via ethrex...</p>';
    try {
      var res = await fetch('/api/v1/approvals/' + encodeURIComponent(addr));
      var d = escapeHtml(await res.json());
      if (!d.ok) {
        out.innerHTML = '<div class="warning-banner">' + d.error + '</div>';
        return false;
      }
      var note = 'Searched blocks ' + d.from_block + ' to ' + d.to_block + ' and recent indexed approvals. Older ones are not listed.';
      if (d.not_checked) {
        note += ' <strong>' + d.not_checked + ' more were found, but their allowance could not be read.</strong>';
      }
      if (!d.items || !d.items.length) {
        out.innerHTML = '<div class="card card-body muted small">No active ERC-20 approvals found for <code>' + d.owner + '</code>. ' + note + '</div>';
        return false;
      }
      var rows = d.items.map(function(it) {
        var badge = it.is_unlimited
          ? '<span class="pill pill-fail">Unlimited Risk</span>'
          : '<span class="pill">' + it.allowance_formatted + '</span>';
        var spenderTxt = it.spender_label ? it.spender_label + ' (' + it.spender.slice(0,10) + '...)' : it.spender;
        return '<tr>' +
          '<td><a href="/token/' + it.token + '"><strong>' + it.token_symbol + '</strong></a><div class="xsmall mono muted">' + it.token.slice(0,14) + '...</div></td>' +
          '<td><a class="mono small" href="/address/' + it.spender + '">' + spenderTxt + '</a></td>' +
          '<td>' + badge + '</td>' +
          '<td class="mono small">#' + it.last_approval_block + '</td>' +
          '<td><button type="button" class="fn-btn" style="margin:0;padding:4px 10px;font-size:0.75rem;" onclick="revokeApproval(\'' + it.token + '\',\'' + it.spender + '\',\'' + d.owner + '\',this)">Revoke</button></td>' +
        '</tr>';
      }).join('');
      out.innerHTML =
        '<div class="card"><div class="card-header"><span>Active Allowances (' + d.count + ')</span><span class="xsmall muted">1-click wallet revoke calls approve(spender, 0)</span></div>' +
        '<div class="table-wrap"><table class="data-table"><thead><tr><th>Token</th><th>Approved Spender</th><th>Allowance</th><th>Last Approval Event</th><th>Action</th></tr></thead><tbody>' +
        rows + '</tbody></table></div><div class="card-body muted small">' + note + '</div></div>';
    } catch(err) {
      out.innerHTML = '<div class="warning-banner">Scan failed: ' + escapeHtml(String(err)) + '</div>';
    }
    return false;
  };

  window.revokeApproval = async function(token, spender, owner, btn) {
    var show = function(text, kind, txHash) {
      var link = document.createElement('a');
      link.className = 'pill ' + kind;
      link.href = '/tx/' + txHash;
      link.textContent = text;
      btn.replaceWith(link);
      btn = link;
    };
    var txHash;
    try {
      btn.textContent = 'Signing...';
      var account = await walletAccount(owner);
      var data = '0x095ea7b3' + spender.toLowerCase().replace('0x','').padStart(64, '0') + '0'.repeat(64);
      txHash = await window.ethereum.request({
        method: 'eth_sendTransaction',
        params: [{ from: account, to: token, data: data }]
      });
    } catch(err) {
      btn.textContent = 'Revoke';
      alert('Revoke failed: ' + (err.message || err));
      return;
    }
    // A hash only says that it was sent. What counts is the allowance after it was included.
    show('Submitted →', '', txHash);
    try {
      var receipt = null;
      for (var i = 0; i < 60 && !receipt; i++) {
        await new Promise(function(done) { setTimeout(done, 2000); });
        var res = await fetch('/api?module=proxy&action=eth_getTransactionReceipt&txhash=' + txHash);
        receipt = (await res.json()).result;
        if (typeof receipt !== 'object') receipt = null;
      }
      if (!receipt) return;
      if (receipt.status !== '0x1') { show('Failed →', 'pill-fail', txHash); return; }
      show('Included →', '', txHash);
      var left = await (await fetch('/api/v1/allowance?token=' + token + '&owner=' + owner + '&spender=' + spender)).json();
      if (left.allowance === '0') show('Revoked →', 'pill-success', txHash);
      else if (left.allowance) show('Not revoked →', 'pill-fail', txHash);
    } catch(err) {
      // The last state that is known stays.
    }
  };
})();
"##;
