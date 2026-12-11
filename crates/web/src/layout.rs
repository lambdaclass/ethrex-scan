use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use ethrex_scan_primitives::{
    Address, ChainStats, DailyStat, format_gwei, format_u64_commas, lookup_label,
};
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

pub fn page_shell(
    title: &str,
    stats: &ChainStats,
    active_nav: &str,
    show_top_search: bool,
    body: Markup,
) -> HtmlPage {
    let gas_gwei = format_gwei(stats.base_fee_wei);
    let price_sign = if stats.eth_change_24h_pct >= 0.0 {
        "+"
    } else {
        ""
    };
    let price_class = if stats.eth_change_24h_pct >= 0.0 {
        "up"
    } else {
        "down"
    };

    HtmlPage(html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) " | ethrex-scan" }
                link rel="stylesheet" href="/assets/app.css";
                script {
                    (PreEscaped("try{var t=localStorage.getItem('ethrex_scan_theme');if(t)document.documentElement.setAttribute('data-theme',t);}catch(e){}"))
                }
            }
            body {
                // Top Slim Utility Bar (exact Etherscan hierarchy)
                div class="topbar" {
                    div class="container topbar-inner" {
                        div class="topbar-metrics" {
                            span {
                                "ETH Price: "
                                strong { "$" (format!("{:.2}", stats.eth_price_usd)) }
                                " "
                                span class=(price_class) {
                                    "(" (price_sign) (format!("{:.2}%", stats.eth_change_24h_pct)) ")"
                                }
                            }
                            span {
                                "Gas: "
                                a href="/gastracker" { strong { (gas_gwei) " Gwei" } }
                            }
                            span class="xsmall" {
                                "Backend: "
                                strong { (stats.ethrex_client_version) }
                            }
                        }
                        div class="topbar-right" {
                            @if show_top_search {
                                form class="topbar-search" action="/search" method="get" {
                                    input type="text" name="q" placeholder="Search by Address / Txn Hash / Block / Token" autocomplete="off";
                                    span class="kbd" { "/" }
                                }
                            }
                            button type="button" class="icon-btn" onclick="toggleTheme()" title="Toggle Light / Dark Theme" {
                                "Theme"
                            }
                            span class="pill" title="Connected Network" {
                                (stats.network_name)
                            }
                        }
                    }
                }

                // Primary Navbar
                header class="navbar" {
                    div class="container navbar-inner" {
                        a href="/" class="brand" {
                            span class="brand-mark" { "E" }
                            span { "ethrex-scan" }
                        }
                        nav class="nav-links" {
                            a href="/" class=(if active_nav == "home" { "active" } else { "" }) { "Home" }
                            a href="/blocks" class=(if active_nav == "blocks" { "active" } else { "" }) { "Blocks" }
                            a href="/txs" class=(if active_nav == "txs" { "active" } else { "" }) { "Transactions" }
                            a href="/tokens" class=(if active_nav == "tokens" { "active" } else { "" }) { "Tokens" }
                            a href="/tokentxns" class=(if active_nav == "tokentxns" { "active" } else { "" }) { "Token Transfers" }
                            a href="/gastracker" class=(if active_nav == "gas" { "active" } else { "" }) { "Gas Tracker" }
                            a href="/verifyContract" class=(if active_nav == "verify" { "active" } else { "" }) { "Verify" }
                            a href="/apis" class=(if active_nav == "apis" { "active" } else { "" }) { "APIs" }
                        }
                    }
                }

                main {
                    (body)
                }

                footer class="footer" {
                    div class="container footer-inner" {
                        div {
                            strong { "ethrex-scan" }
                            " — Open-source Ethereum Explorer (MIT / Apache-2.0) powered by "
                            a href="https://github.com/lambdaclass/ethrex" target="_blank" rel="noopener" { "ethrex" }
                            " • Zero Ads • Sub-millisecond Rust SSR"
                        }
                        div class="small" {
                            "Head: #" (format_u64_commas(stats.head_block))
                            " • Indexed: " (format_u64_commas(stats.indexed_blocks)) " blocks / "
                            (format_u64_commas(stats.indexed_txs)) " txns"
                        }
                    }
                }
                script src="/assets/app.js" defer {}
            }
        }
    })
}

pub fn render_address_link(addr: &Address, show_copy: bool) -> Markup {
    let full = addr.to_checksum();
    let label = lookup_label(addr);
    let display = label
        .map(|l| l.name.to_string())
        .unwrap_or_else(|| addr.short());

    html! {
        span style="display:inline-flex;align-items:center;gap:4px;" {
            a href=(format!("/address/{full}")) title=(full) class=(if label.is_some() { "" } else { "mono" }) {
                (display)
            }
            @if show_copy {
                button type="button" class="copy-btn" title="Copy Address"
                    onclick=(format!("copyText(this,'{full}')")) { "⧉" }
            }
        }
    }
}

pub fn render_copy_btn(text: &str) -> Markup {
    html! {
        button type="button" class="copy-btn" title="Copy to clipboard"
            onclick=(format!("copyText(this,'{text}')")) { "⧉" }
    }
}

pub fn render_sparkline_svg(history: &[DailyStat]) -> Markup {
    if history.len() < 2 {
        return html! { span class="muted small" { "Collecting history..." } };
    }
    let min = history.iter().map(|d| d.tx_count).min().unwrap_or(0) as f64;
    let max = history.iter().map(|d| d.tx_count).max().unwrap_or(1) as f64;
    let span = (max - min).max(1.0);
    let w = 340.0;
    let h = 88.0;
    let pad = 8.0;
    let mut points = String::new();
    for (i, d) in history.iter().enumerate() {
        let x = pad + (i as f64 / (history.len() - 1) as f64) * (w - 2.0 * pad);
        let y = (h - pad) - ((d.tx_count as f64 - min) / span) * (h - 2.0 * pad);
        points.push_str(&format!("{x:.1},{y:.1} "));
    }

    html! {
        svg viewBox="0 0 340 88" width="100%" height="88" style="display:block;" {
            polyline fill="none" stroke="#0784c3" stroke-width="2" stroke-linejoin="round" points=(points) {}
        }
    }
}

pub fn render_pager(base_url: &str, page: usize, total_pages: usize) -> Markup {
    let sep = if base_url.contains('?') { "&" } else { "?" };
    let prev = page.saturating_sub(1).max(1);
    let next = (page + 1).min(total_pages);
    html! {
        div class="pager" {
            a href=(format!("{base_url}{sep}p=1")) class=(if page <= 1 { "disabled" } else { "" }) { "First" }
            a href=(format!("{base_url}{sep}p={prev}")) class=(if page <= 1 { "disabled" } else { "" }) { "‹" }
            span { "Page " (page) " of " (total_pages) }
            a href=(format!("{base_url}{sep}p={next}")) class=(if page >= total_pages { "disabled" } else { "" }) { "›" }
            a href=(format!("{base_url}{sep}p={total_pages}")) class=(if page >= total_pages { "disabled" } else { "" }) { "Last" }
        }
    }
}
