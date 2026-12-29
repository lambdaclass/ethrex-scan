use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use ethrex_scan_primitives::{
    Address, ChainStats, DailyStat, external_lookups_enabled, format_gwei, format_price_usd,
    format_u64_commas, lookup_label_record,
};
use ethrex_scan_storage::PageResult;
use maud::{DOCTYPE, Markup, PreEscaped, html};

/// Zero-overhead HTML response wrapper around compile-time Maud markup.
pub struct HtmlPage(pub Markup);

impl IntoResponse for HtmlPage {
    fn into_response(self) -> Response {
        (
            [(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            )],
            self.0.into_string(),
        )
            .into_response()
    }
}

pub fn icon_eth() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="15" height="15" viewBox="0 0 256 417" fill="currentColor"><path d="M127.961 0l-2.795 9.5v275.668l2.795 2.79 127.962-75.638z" opacity=".82"/><path d="M127.962 0L0 212.32l127.962 75.639V154.158z"/><path d="M127.961 312.187l-1.575 1.92v98.199l1.575 4.6L256 236.587z" opacity=".82"/><path d="M127.962 416.905v-104.72L0 236.585z"/></svg>"#))
    }
}

pub fn icon_gas() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 22V6a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v16"/><path d="M3 22h12"/><path d="M7 10h4"/><path d="M15 10h2a2 2 0 0 1 2 2v5a2 2 0 0 0 2 2v-7l-3-3"/></svg>"#))
    }
}

pub fn icon_block() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/><polyline points="3.27 6.96 12 12.01 20.73 6.96"/><line x1="12" y1="22.08" x2="12" y2="12"/></svg>"#))
    }
}

pub fn icon_tx() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="8" y1="13" x2="16" y2="13"/><line x1="8" y1="17" x2="13" y2="17"/></svg>"#))
    }
}

pub fn icon_globe() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85"><circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>"#))
    }
}

pub fn icon_gauge() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round"><path d="M12 14l4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/></svg>"#))
    }
}

pub fn icon_search() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>"#))
    }
}

pub fn icon_eye() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/></svg>"#))
    }
}

pub fn icon_copy() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>"#))
    }
}

pub fn icon_theme() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/></svg>"#))
    }
}

pub fn icon_bolt() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>"#))
    }
}

pub fn icon_flame() -> Markup {
    html! {
        (PreEscaped(r##"<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#f97316" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"/></svg>"##))
    }
}

pub fn icon_chevron_down() -> Markup {
    html! {
        (PreEscaped(r#"<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>"#))
    }
}

pub fn help_q(tooltip: &str) -> Markup {
    html! {
        span class="q-help" title=(tooltip) { "?" }
    }
}

pub fn method_pill_class(method: &str) -> &'static str {
    match method {
        "Transfer" | "Transfer From" | "Safe Transfer From" => "pill pill-info pill-method",
        "Swap"
        | "Execute"
        | "Multicall"
        | "Exact Input Single"
        | "Exact Input"
        | "Unoswap"
        | "Swap Exact Tokens"
        | "Swap Exact ETH"
        | "Swap Tokens For ETH" => "pill pill-violet pill-method",
        "Approve" | "Permit" | "Set Approval For All" => "pill pill-out pill-method",
        "Contract Creation" | "Deposit" | "Supply" => "pill pill-success pill-method",
        _ => "pill pill-method",
    }
}

pub fn address_avatar(addr: &Address) -> Markup {
    let palette = [
        "#14120f", "#d9480f", "#9a3412", "#047857", "#44403c", "#b45309", "#7c2d12", "#292524",
    ];
    let bg = palette[(addr.0[0] as usize) % palette.len()];
    let initials = format!("{:02X}", addr.0[1]);
    html! {
        span class="addr-avatar" style=(format!("background:{bg};")) { (initials) }
    }
}

pub fn page_shell(
    title: &str,
    stats: &ChainStats,
    active_nav: &str,
    show_top_search: bool,
    body: Markup,
) -> HtmlPage {
    let gas_gwei = format_gwei(stats.base_fee_wei);

    HtmlPage(html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) " | ethrex-scan" }
                @if external_lookups_enabled() {
                link rel="preconnect" href="https://fonts.googleapis.com";
                link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="";
                link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500;600;700&family=Space+Grotesk:wght@600;700&display=swap";
                }
                link rel="stylesheet" href="/assets/app.css";
                script {
                    (PreEscaped("try{var t=localStorage.getItem('ethrex_scan_theme');if(t)document.documentElement.setAttribute('data-theme',t);}catch(e){}"))
                }
            }
            body data-chain-id=(stats.chain_id) {
                // Slim Telemetry Top Bar
                div class="topbar" {
                    div class="container topbar-inner" {
                        div class="topbar-metrics" {
                            @if let Some(price) = stats.eth_price_usd {
                                span {
                                    "ETH Price: "
                                    a href="/" { strong { (format_price_usd(price)) } }
                                    @if let Some(change) = stats.eth_change_24h_pct {
                                        " "
                                        span class=(if change >= 0.0 { "up" } else { "down" }) {
                                            (format!("({change:+.2}%)"))
                                        }
                                    }
                                }
                                span class="topbar-sep" {}
                            }
                            // The node has not said anything yet.
                            @if stats.chain_id != 0 {
                                span style="display:inline-flex;align-items:center;gap:5px;" {
                                    (icon_gas())
                                    "Gas: "
                                    a href="/gastracker" { strong { (gas_gwei) " Gwei" } }
                                }
                                span class="topbar-sep" {}
                            }
                            span class="xsmall" title="LambdaClass Execution + Consensus Stack" {
                                "Stack: "
                                a href="/beacon" {
                                    strong { "ethrex" } " + " strong { "ethlambda" }
                                }
                            }
                        }
                        div class="topbar-right" {
                            @if show_top_search {
                                form class="topbar-search" action="/search" method="get" {
                                    (icon_search())
                                    input type="text" name="q" placeholder="Search by Address / Txn Hash / Block / Token" autocomplete="off";
                                    span class="kbd" { "/" }
                                }
                            }
                            button type="button" class="icon-btn" onclick="toggleTheme()" title="Switch Light / Dark Mode" {
                                (icon_theme())
                            }
                            a href="/beacon" class="icon-btn" title="Ethereum Network & Consensus" {
                                (icon_eth())
                                span { (stats.network_name) }
                            }
                        }
                    }
                }

                // Sticky Primary Navbar
                header class="navbar" {
                    div class="container navbar-inner" {
                        a href="/" class="brand" {
                            span class="brand-mark" {
                                (PreEscaped(r#"<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 21 7 21 17 12 22 3 17 3 7 12 2"/><polyline points="3.27 6.96 12 12 20.73 6.96"/><line x1="12" y1="22" x2="12" y2="12"/></svg>"#))
                            }
                            span { "ethrex-scan" }
                            span class="brand-sub" { "OSS" }
                        }
                        nav class="nav-links" {
                            div class="nav-item" {
                                a href="/" class=(if active_nav == "home" { "nav-link active" } else { "nav-link" }) { "Home" }
                            }
                            div class="nav-item" {
                                a href="/txs" class=(if active_nav == "blocks" || active_nav == "txs" || active_nav == "beacon" { "nav-link active" } else { "nav-link" }) {
                                    "Blockchain" (icon_chevron_down())
                                }
                                div class="dropdown-menu" {
                                    a href="/txs" { span { "Transactions" } }
                                    a href="/txsPending" { span { "Pending Transactions" } }
                                    a href="/txsInternal" { span { "Contract Internal Txns" } }
                                    a href="/blobs" { span { "EIP-4844 Blobs" } }
                                    a href="/blocks" { span { "View Blocks" } }
                                    a href="/blocks_forked" { span { "Forked Blocks (Reorgs)" } }
                                    div class="dropdown-divider" {}
                                    a href="/advanced-filter" { span { "Advanced Filter" } }
                                    a href="/charts" { span { "Charts & Statistics" } }
                                    a href="/beacon" { span { "Beacon Consensus (ethlambda)" } }
                                    a href="/gastracker" { span { "Gas Tracker" } }
                                }
                            }
                            div class="nav-item" {
                                a href="/tokens" class=(if active_nav == "tokens" || active_nav == "tokentxns" { "nav-link active" } else { "nav-link" }) {
                                    "Tokens" (icon_chevron_down())
                                }
                                div class="dropdown-menu" {
                                    a href="/tokens" { span { "Top Tokens (ERC-20)" } }
                                    a href="/tokentxns" { span { "Token Transfers (ERC-20)" } }
                                    div class="dropdown-divider" {}
                                    a href="/tokenapprovalchecker" { span { "Token Approvals Checker" } }
                                }
                            }
                            div class="nav-item" {
                                a href="/apis" class=(if active_nav == "apis" || active_nav == "verify" { "nav-link active" } else { "nav-link" }) {
                                    "Developers" (icon_chevron_down())
                                }
                                div class="dropdown-menu" {
                                    a href="/simulate" { span { "Tx Simulator & Debugger" } }
                                    a href="/verifyContract" { span { "Verify Contract (solc)" } }
                                    a href="/opcode-tool" { span { "Bytecode Opcode Disassembler" } }
                                    a href="/pushTx" { span { "Broadcast Raw Transaction" } }
                                    div class="dropdown-divider" {}
                                    a href="/apis" { span { "API Documentation (V1/V2)" } }
                                    a href="/unitconverter" { span { "Unit Converter" } }
                                }
                            }
                            div class="nav-item" {
                                a href="/gastracker" class=(if active_nav == "gas" || active_nav == "tools" { "nav-link active" } else { "nav-link" }) {
                                    "More" (icon_chevron_down())
                                }
                                div class="dropdown-menu" {
                                    a href="/tokenapprovalchecker" { span { "Token Approvals & Revoker" } }
                                    a href="/advanced-filter" { span { "Advanced Filter + CSV" } }
                                    a href="/blobs" { span { "EIP-4844 Blob Explorer" } }
                                    a href="/gastracker" { span { "Gas Tracker" } }
                                    a href="/unitconverter" { span { "Unit Converter" } }
                                    a href="/beacon" { span { "ethlambda Beacon Status" } }
                                }
                            }
                        }
                    }
                }

                main {
                    @if let Some(reason) = &stats.index_error {
                        div class="container" {
                            div class="warning-banner" style="margin-top:12px;" {
                                "The index is not up to date: " (reason)
                            }
                        }
                    }
                    (body)
                }

                div id="tx-preview-popover" class="popover-card" {}

                footer class="footer" {
                    div class="container" {
                        div class="footer-grid" {
                            div {
                                div class="brand" style="margin-bottom:8px;font-size:1rem;" {
                                    span class="brand-mark" style="width:24px;height:24px;" {
                                        (PreEscaped(r#"<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4"><polygon points="12 2 21 7 21 17 12 22 3 17 3 7 12 2"/></svg>"#))
                                    }
                                    span { "ethrex-scan" }
                                }
                                p class="small muted" style="margin:0;max-width:340px;" {
                                    "Ultra-fast, zero-ad, open-source Ethereum block explorer written in Rust on LambdaClass's ethrex + ethlambda stack."
                                }
                            }
                            div {
                                h4 class="footer-heading" { "Blockchain" }
                                ul class="footer-list" {
                                    li { a href="/blocks" { "View Blocks" } }
                                    li { a href="/txs" { "Transactions" } }
                                    li { a href="/tokens" { "Top Tokens" } }
                                    li { a href="/tokentxns" { "Token Transfers" } }
                                }
                            }
                            div {
                                h4 class="footer-heading" { "Developers" }
                                ul class="footer-list" {
                                    li { a href="/simulate" { "Tx Simulator" } }
                                    li { a href="/apis" { "Etherscan V1/V2 API" } }
                                    li { a href="/verifyContract" { "Verify Contract" } }
                                    li { a href="/gastracker" { "Gas Tracker" } }
                                }
                            }
                            div {
                                h4 class="footer-heading" { "LambdaClass Stack" }
                                ul class="footer-list" {
                                    li { a href="https://github.com/lambdaclass/ethrex" target="_blank" rel="noopener" { "ethrex (Execution)" } }
                                    li { a href="https://github.com/lambdaclass/ethlambda" target="_blank" rel="noopener" { "ethlambda (Consensus)" } }
                                    li { a href="/beacon" { "Live Beacon Status" } }
                                    li { a href="/healthz" { "Node Health JSON" } }
                                }
                            }
                        }
                        div class="footer-bottom" {
                            div { "Dual-licensed MIT / Apache-2.0 • Zero Ads • Zero Tracking" }
                            div class="mono xsmall" {
                                @if stats.chain_id != 0 { "EL #" (format_u64_commas(stats.head_block)) }
                                @if let Some(beacon) = &stats.beacon {
                                    " • CL Slot " (format_u64_commas(beacon.head_slot))
                                    " • Finalized Epoch " (beacon.finalized_epoch)
                                }
                            }
                        }
                    }
                }
                script src="/assets/app.js" defer {}
            }
        }
    })
}

pub fn render_address_link(addr: &Address, show_copy: bool) -> Markup {
    render_address_link_styled(addr, show_copy, false)
}

pub fn render_address_link_subtle(addr: &Address, show_copy: bool) -> Markup {
    render_address_link_styled(addr, show_copy, true)
}

fn render_address_link_styled(addr: &Address, show_copy: bool, subtle_hex: bool) -> Markup {
    let full = addr.to_checksum();
    let label = lookup_label_record(addr);

    html! {
        span style="display:inline-flex;align-items:center;gap:4px;" {
            @if let Some(lbl) = label {
                a href=(format!("/address/{full}")) title=(full)
                  class=(if lbl.is_warning { "pill pill-fail" } else { "entity-chip" }) {
                    (lbl.name_tag)
                }
            } @else {
                a href=(format!("/address/{full}")) title=(full)
                  class=(if subtle_hex { "mono addr-ink" } else { "mono" }) {
                    (addr.short())
                }
            }
            @if show_copy {
                button type="button" class="copy-btn" title="Copy Address"
                    onclick=(format!("copyText(this,'{full}')")) { (icon_copy()) }
            }
        }
    }
}

pub fn render_copy_btn(text: &str) -> Markup {
    html! {
        button type="button" class="copy-btn" title="Copy to clipboard"
            onclick=(format!("copyText(this,'{text}')")) { (icon_copy()) }
    }
}

pub fn render_sparkline_svg(history: &[DailyStat]) -> Markup {
    if history.len() < 2 {
        return html! { span class="muted small" { "Collecting history..." } };
    }
    let min = history.iter().map(|d| d.tx_count).min().unwrap_or(0) as f64;
    let max = history.iter().map(|d| d.tx_count).max().unwrap_or(1) as f64;
    let span = (max - min).max(1.0);
    let w = 360.0;
    let h = 72.0;
    let pad_l = 36.0;
    let pad_r = 10.0;
    let pad_y = 8.0;
    let mut points = String::new();
    let mut last_x = pad_l;
    let mut last_y = h - pad_y;
    for (i, d) in history.iter().enumerate() {
        let x = pad_l + (i as f64 / (history.len() - 1) as f64) * (w - pad_l - pad_r);
        let y = (h - pad_y) - ((d.tx_count as f64 - min) / span) * (h - 2.0 * pad_y);
        points.push_str(&format!("{x:.1},{y:.1} "));
        last_x = x;
        last_y = y;
    }
    let label = |n: f64| match n {
        n if n >= 1e6 => format!("{:.1}M", n / 1e6),
        n if n >= 1e3 => format!("{:.1}K", n / 1e3),
        n => format!("{n:.0}"),
    };
    let (max_lbl, min_lbl) = (label(max), label(min));
    let area_points = format!(
        "{pad_l:.1},{:.1} {points}{:.1},{:.1}",
        h - pad_y,
        w - pad_r,
        h - pad_y
    );

    html! {
        svg viewBox="0 0 360 72" width="100%" height="72" style="display:block;" {
            defs {
                linearGradient id="burntOrangeGrad" x1="0" y1="0" x2="0" y2="1" {
                    stop offset="0%" stop-color="#d9480f" stop-opacity="0.24" {}
                    stop offset="100%" stop-color="#d9480f" stop-opacity="0.0" {}
                }
            }
            line x1="36" y1="8" x2="350" y2="8" stroke="currentColor" stroke-opacity="0.1" stroke-dasharray="3 3" {}
            line x1="36" y1="36" x2="350" y2="36" stroke="currentColor" stroke-opacity="0.1" stroke-dasharray="3 3" {}
            line x1="36" y1="64" x2="350" y2="64" stroke="currentColor" stroke-opacity="0.14" {}
            text x="2" y="12" font-size="9" fill="currentColor" opacity="0.58" font-family="monospace" { (max_lbl) }
            text x="2" y="66" font-size="9" fill="currentColor" opacity="0.58" font-family="monospace" { (min_lbl) }
            polygon fill="url(#burntOrangeGrad)" points=(area_points) {}
            polyline fill="none" stroke="#d9480f" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round" points=(points) {}
            circle cx=(format!("{last_x:.1}")) cy=(format!("{last_y:.1}")) r="3.8" fill="#d9480f" stroke="#fffefb" stroke-width="1.6" {}
        }
    }
}

pub fn render_pager<T>(base_url: &str, result: &PageResult<T>) -> Markup {
    let sep = if base_url.contains('?') { "&" } else { "?" };
    let (page, last) = (result.page, result.last_page());
    let link = |to: usize, text: &str, enabled: bool| {
        html! {
            a href=(format!("{base_url}{sep}p={to}")) class=(if enabled { "" } else { "disabled" }) { (text) }
        }
    };
    html! {
        div class="pager" {
            (link(1, "First", page > 1))
            (link(page.saturating_sub(1).max(1), "‹", page > 1))
            span class="num" { "Page " (page) @if let Some(last) = last { " of " (last) } }
            (link(page.saturating_add(1), "›", result.has_more))
            @if let Some(last) = last { (link(last, "Last", result.has_more)) }
        }
    }
}
