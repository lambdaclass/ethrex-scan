use crate::layout::{
    HtmlPage, page_shell, render_address_link, render_copy_btn, render_pager, render_sparkline_svg,
};
use ethrex_scan_decoder::split_calldata_words;
use ethrex_scan_primitives::{
    Address, Block, CallTrace, ChainStats, ContractInfo, TokenInfo, TokenTransfer, Transaction,
    WEI_PER_GWEI, format_age, format_eth, format_eth_short, format_gwei, format_token_amount,
    format_u64_commas, format_usd, format_utc, format_utc_long, lookup_known_token, lookup_label,
};
use ethrex_scan_storage::PageResult;
use maud::{Markup, html};

pub fn home_page(stats: &ChainStats, blocks: &[Block], txs: &[Transaction]) -> HtmlPage {
    let body = html! {
        section class="hero" {
            div class="container" {
                h1 { "The Ethereum Blockchain Explorer" }
                form class="hero-search" action="/search" method="get" {
                    select name="filter" aria-label="Filter" {
                        option value="all" { "All Filters" }
                        option value="address" { "Addresses" }
                        option value="tx" { "Txn Hash" }
                        option value="block" { "Blocks" }
                        option value="token" { "Tokens" }
                    }
                    input type="text" name="q" placeholder="Search by Address / Txn Hash / Block / Token / Label" autocomplete="off";
                    button type="submit" { "Search" }
                }
                div class="hero-sub" {
                    "Powered by " strong { "ethrex" } " • Open Source (MIT/Apache-2.0) • Press "
                    code { "/" } " anywhere to search"
                }
            }
        }

        div class="container" {
            // 4-Cell Overview Stats Card (exact Etherscan proportions)
            div class="card overview-card" {
                div class="overview-col" {
                    div class="stat-row" {
                        div {
                            div class="stat-label" { "Ether Price" }
                            div class="stat-value" {
                                "$" (format!("{:.2}", stats.eth_price_usd))
                                " "
                                span class="small muted" { "(" (format!("{:+.2}%", stats.eth_change_24h_pct)) ")" }
                            }
                        }
                    }
                    div class="stat-row stat-divider" {
                        div {
                            div class="stat-label" { "Indexed Ledger" }
                            div class="stat-value" {
                                (format_u64_commas(stats.indexed_blocks)) " Blocks • "
                                (format_u64_commas(stats.indexed_txs)) " Txns"
                            }
                        }
                    }
                }

                div class="overview-col" {
                    div class="stat-row" {
                        div {
                            div class="stat-label" { "Latest Head" }
                            div class="stat-value" {
                                a href=(format!("/block/{}", stats.head_block)) {
                                    "#" (format_u64_commas(stats.head_block))
                                }
                                " "
                                span class="small muted" { "(" (format!("{:.1}", stats.tps)) " TPS)" }
                            }
                        }
                        div style="text-align:right;" {
                            div class="stat-label" { "Med Gas Price" }
                            div class="stat-value" {
                                a href="/gastracker" { (format_gwei(stats.base_fee_wei)) " Gwei" }
                            }
                        }
                    }
                    div class="stat-row stat-divider" {
                        div {
                            div class="stat-label" { "Last Finalized Block" }
                            div class="stat-value" { (format_u64_commas(stats.finalized_block)) }
                        }
                        div style="text-align:right;" {
                            div class="stat-label" { "Last Safe Block" }
                            div class="stat-value" { (format_u64_commas(stats.safe_block)) }
                        }
                    }
                }

                div class="overview-col" {
                    div class="stat-row" {
                        div class="stat-label" { "Transaction History in 14 Days" }
                        span id="live-feed-indicator" class="pill pill-success" {
                            "Live • ethrex"
                        }
                    }
                    (render_sparkline_svg(&stats.daily_tx_history))
                }
            }

            // 50/50 Latest Blocks + Latest Transactions
            div class="feed-grid" {
                div class="card" {
                    div class="card-header" {
                        span { "Latest Blocks" }
                        span class="xsmall muted" { "12s slots" }
                    }
                    div {
                        @if blocks.is_empty() {
                            div class="card-body muted small" {
                                "Waiting for blocks from ethrex RPC... Ensure your ethrex node is running or set ETHREX_RPC_URL."
                            }
                        } @else {
                            @for b in blocks {
                                div class="feed-row" {
                                    div class="feed-icon" { "Bk" }
                                    div {
                                        div {
                                            a href=(format!("/block/{}", b.number)) { (b.number) }
                                        }
                                        div class="xsmall muted" { (format_age(b.timestamp)) }
                                    }
                                    div {
                                        div class="small" {
                                            "Fee Recipient "
                                            (render_address_link(&b.miner, false))
                                        }
                                        div class="xsmall muted" {
                                            a href=(format!("/txs?block={}", b.number)) {
                                                (b.tx_count) " txns"
                                            }
                                            " in 12 secs"
                                        }
                                    }
                                    div {
                                        span class="pill" { (format_eth_short(b.reward_wei())) " ETH" }
                                    }
                                }
                            }
                        }
                    }
                    div class="card-footer" {
                        a href="/blocks" { "View All Blocks →" }
                    }
                }

                div class="card" {
                    div class="card-header" {
                        span { "Latest Transactions" }
                        span class="xsmall muted" { "Decoded live" }
                    }
                    div {
                        @if txs.is_empty() {
                            div class="card-body muted small" {
                                "No transactions indexed yet. Once ethrex streams blocks, live transactions appear here."
                            }
                        } @else {
                            @for tx in txs {
                                div class="feed-row" {
                                    div class="feed-icon" { "Tx" }
                                    div {
                                        div class="mono" {
                                            a href=(format!("/tx/{}", tx.hash)) title=(tx.hash.to_hex()) {
                                                (tx.hash.short())
                                            }
                                        }
                                        div class="xsmall muted" { (format_age(tx.timestamp)) }
                                    }
                                    div {
                                        div class="small" {
                                            "From " (render_address_link(&tx.from, false))
                                        }
                                        div class="small" {
                                            @if let Some(to) = &tx.to {
                                                "To " (render_address_link(to, false))
                                            } @else {
                                                span class="pill" { "Contract Creation" }
                                            }
                                        }
                                    }
                                    div {
                                        span class="pill" { (format_eth_short(tx.value_wei)) " ETH" }
                                    }
                                }
                            }
                        }
                    }
                    div class="card-footer" {
                        a href="/txs" { "View All Transactions →" }
                    }
                }
            }
        }
    };

    page_shell("Ethereum Blockchain Explorer", stats, "home", false, body)
}

pub fn blocks_page(stats: &ChainStats, page: &PageResult<Block>) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Blocks" }
                (render_pager("/blocks", page.page, page.total_pages()))
            }
            div class="card" {
                div class="card-header" {
                    span class="small muted" {
                        "Total of " (format_u64_commas(page.total as u64)) " indexed blocks"
                    }
                    span class="xsmall muted" { "Click 'Age' to toggle UTC timestamps" }
                }
                div class="table-wrap" {
                    table class="data-table" {
                        thead {
                            tr {
                                th { "Block" }
                                th {
                                    span class="age-toggle age-header-label" onclick="toggleAgeUtc()" { "Age" }
                                }
                                th { "Txn" }
                                th { "Fee Recipient" }
                                th { "Gas Used" }
                                th { "Gas Limit" }
                                th { "Base Fee" }
                                th { "Reward" }
                                th { "Burnt Fees (ETH)" }
                            }
                        }
                        tbody {
                            @for b in &page.items {
                                tr {
                                    td { a href=(format!("/block/{}", b.number)) { (b.number) } }
                                    td {
                                        span data-age=(format_age(b.timestamp)) data-utc=(format_utc(b.timestamp)) {
                                            (format_age(b.timestamp))
                                        }
                                    }
                                    td { a href=(format!("/txs?block={}", b.number)) { (b.tx_count) } }
                                    td { (render_address_link(&b.miner, true)) }
                                    td {
                                        (format_u64_commas(b.gas_used))
                                        " "
                                        span class="xsmall muted" { "(" (format!("{:.1}%", b.gas_used_pct())) ")" }
                                        span class="progress" {
                                            span style=(format!("width:{:.0}%", b.gas_used_pct().min(100.0))) {}
                                        }
                                    }
                                    td { (format_u64_commas(b.gas_limit)) }
                                    td {
                                        @if let Some(bf) = b.base_fee_per_gas {
                                            (format_gwei(bf)) " Gwei"
                                        } @else {
                                            "—"
                                        }
                                    }
                                    td { (format_eth_short(b.reward_wei())) " ETH" }
                                    td { (format_eth_short(b.burnt_fees_wei)) " ETH" }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    page_shell("Blocks", stats, "blocks", true, body)
}

pub fn block_detail_page(stats: &ChainStats, block: &Block) -> HtmlPage {
    let status = if block.number <= stats.finalized_block {
        ("Finalized", "pill pill-success")
    } else if block.number <= stats.safe_block {
        ("Safe", "pill pill-success")
    } else {
        ("Unfinalized", "pill")
    };

    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" {
                    "Block "
                    span class="muted" { "#" (block.number) }
                }
                div class="pager" {
                    @if block.number > 0 {
                        a href=(format!("/block/{}", block.number - 1)) { "‹ Prev" }
                    }
                    a href=(format!("/block/{}", block.number + 1)) { "Next ›" }
                }
            }

            div class="card" {
                div class="kv-list" {
                    div class="kv-row" {
                        div class="kv-label" { "Block Height:" }
                        div class="kv-val" { strong { (block.number) } }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Status:" }
                        div class="kv-val" { span class=(status.1) { (status.0) } }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Timestamp:" }
                        div class="kv-val" {
                            (format_age(block.timestamp)) " (" (format_utc_long(block.timestamp)) ")"
                        }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Transactions:" }
                        div class="kv-val" {
                            a href=(format!("/txs?block={}", block.number)) {
                                (block.tx_count) " transactions"
                            }
                            " in this block"
                        }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Withdrawals:" }
                        div class="kv-val" { (block.withdrawals_count) " withdrawals in this block" }
                    }
                    div class="kv-sep" {}
                    div class="kv-row" {
                        div class="kv-label" { "Fee Recipient:" }
                        div class="kv-val" { (render_address_link(&block.miner, true)) }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Block Reward:" }
                        div class="kv-val" {
                            (format_eth(block.reward_wei())) " ETH "
                            span class="small muted" {
                                "(Fees: " (format_eth(block.total_fees_wei)) " − Burnt: " (format_eth(block.burnt_fees_wei)) ")"
                            }
                        }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Size:" }
                        div class="kv-val" { (format_u64_commas(block.size)) " bytes" }
                    }
                    div class="kv-sep" {}
                    div class="kv-row" {
                        div class="kv-label" { "Gas Used:" }
                        div class="kv-val" {
                            (format_u64_commas(block.gas_used)) " (" (format!("{:.2}%", block.gas_used_pct())) ")"
                            span class="progress" {
                                span style=(format!("width:{:.0}%", block.gas_used_pct().min(100.0))) {}
                            }
                        }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Gas Limit:" }
                        div class="kv-val" { (format_u64_commas(block.gas_limit)) }
                    }
                    @if let Some(bf) = block.base_fee_per_gas {
                        div class="kv-row" {
                            div class="kv-label" { "Base Fee Per Gas:" }
                            div class="kv-val" {
                                (format_eth(bf)) " ETH (" (format_gwei(bf)) " Gwei)"
                            }
                        }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Burnt Fees:" }
                        div class="kv-val" { "🔥 " (format_eth(block.burnt_fees_wei)) " ETH" }
                    }
                    @if let Some(bg) = block.blob_gas_used {
                        div class="kv-row" {
                            div class="kv-label" { "Blob Gas Used (EIP-4844):" }
                            div class="kv-val" { (format_u64_commas(bg)) }
                        }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Extra Data:" }
                        div class="kv-val" {
                            (block.extra_data_utf8())
                            " "
                            span class="mono muted xsmall" { "(0x" (hex::encode(&block.extra_data)) ")" }
                        }
                    }
                    div class="kv-sep" {}
                    div class="kv-row" {
                        div class="kv-label" { "Hash:" }
                        div class="kv-val mono" { (block.hash) " " (render_copy_btn(&block.hash.to_hex())) }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Parent Hash:" }
                        div class="kv-val mono" {
                            a href=(format!("/block/{}", block.number.saturating_sub(1))) { (block.parent_hash) }
                        }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "StateRoot:" }
                        div class="kv-val mono" { (block.state_root) }
                    }
                }
            }
        }
    };

    page_shell(&format!("Block #{}", block.number), stats, "blocks", true, body)
}

pub fn tx_table(
    txs: &[Transaction],
    perspective_addr: Option<Address>,
) -> Markup {
    html! {
        div class="table-wrap" {
            table class="data-table" {
                thead {
                    tr {
                        th { "Transaction Hash" }
                        th { "Method" }
                        th { "Block" }
                        th {
                            span class="age-toggle age-header-label" onclick="toggleAgeUtc()" { "Age" }
                        }
                        th { "From" }
                        th {}
                        th { "To" }
                        th { "Amount" }
                        th { "Txn Fee" }
                    }
                }
                tbody {
                    @if txs.is_empty() {
                        tr {
                            td colspan="9" class="muted" style="text-align:center;padding:24px;" {
                                "No matching transactions indexed yet."
                            }
                        }
                    }
                    @for tx in txs {
                        tr {
                            td class="mono" {
                                @if !tx.status {
                                    span class="pill pill-fail" style="margin-right:4px;" title="Reverted" { "!" }
                                }
                                a href=(format!("/tx/{}", tx.hash)) title=(tx.hash.to_hex()) {
                                    (tx.hash.short())
                                }
                            }
                            td {
                                span class="pill pill-method" title=(tx.method_name) { (tx.method_name) }
                            }
                            td {
                                a href=(format!("/block/{}", tx.block_number)) { (tx.block_number) }
                            }
                            td {
                                span data-age=(format_age(tx.timestamp)) data-utc=(format_utc(tx.timestamp)) {
                                    (format_age(tx.timestamp))
                                }
                            }
                            td { (render_address_link(&tx.from, true)) }
                            td {
                                @if let Some(paddr) = perspective_addr {
                                    @if tx.from == paddr && tx.to == Some(paddr) {
                                        span class="pill pill-dir" { "SELF" }
                                    } @else if tx.from == paddr {
                                        span class="pill pill-out pill-dir" { "OUT" }
                                    } @else {
                                        span class="pill pill-success pill-dir" { "IN" }
                                    }
                                } @else {
                                    span class="pill pill-success" { "→" }
                                }
                            }
                            td {
                                @if let Some(to) = &tx.to {
                                    (render_address_link(to, true))
                                } @else if let Some(created) = &tx.created_contract {
                                    span class="pill" { "Create: " (render_address_link(created, false)) }
                                } @else {
                                    span class="pill" { "Contract Creation" }
                                }
                            }
                            td { (format_eth_short(tx.value_wei)) " ETH" }
                            td class="muted small" { (format_eth_short(tx.fee_wei())) }
                        }
                    }
                }
            }
        }
    }
}

pub fn txs_page(
    stats: &ChainStats,
    page: &PageResult<Transaction>,
    block_filter: Option<u64>,
) -> HtmlPage {
    let base_url = match block_filter {
        Some(b) => format!("/txs?block={b}"),
        None => "/txs".to_string(),
    };
    let subtitle = match block_filter {
        Some(b) => format!("For Block #{b}"),
        None => "Latest indexed transactions".to_string(),
    };
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" {
                    "Transactions "
                    span class="small muted" { (subtitle) }
                }
                (render_pager(&base_url, page.page, page.total_pages()))
            }
            div class="card" {
                div class="card-header" {
                    span class="small muted" {
                        "More than " (format_u64_commas(page.total as u64)) " transactions found"
                    }
                }
                (tx_table(&page.items, None))
            }
        }
    };
    page_shell("Transactions", stats, "txs", true, body)
}

pub fn tx_detail_page(
    stats: &ChainStats,
    tx: &Transaction,
    active_tab: &str,
    trace: Option<&CallTrace>,
    trace_err: Option<&str>,
) -> HtmlPage {
    let confirmations = stats.head_block.saturating_sub(tx.block_number);
    let fee_wei = tx.fee_wei();
    let (selector_opt, words) = split_calldata_words(&tx.input);

    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Transaction Details" }
            }

            // Tabs
            div class="tabs" {
                a href=(format!("/tx/{}", tx.hash))
                  class=(if active_tab == "overview" { "tab active" } else { "tab" }) { "Overview" }
                a href=(format!("/tx/{}?tab=logs", tx.hash))
                  class=(if active_tab == "logs" { "tab active" } else { "tab" }) {
                    "Logs (" (tx.logs.len()) ")"
                }
                a href=(format!("/tx/{}?tab=traces", tx.hash))
                  class=(if active_tab == "traces" { "tab active" } else { "tab" }) {
                    "Internal Traces (ethrex)"
                }
                a href=(format!("/tx/{}?tab=state", tx.hash))
                  class=(if active_tab == "state" { "tab active" } else { "tab" }) {
                    "State"
                }
            }

            @if active_tab == "logs" {
                div class="card" {
                    div class="card-header" {
                        span { "Transaction Receipt Event Logs (" (tx.logs.len()) ")" }
                    }
                    div class="card-body" {
                        @if tx.logs.is_empty() {
                            p class="muted" { "No event logs emitted by this transaction." }
                        }
                        @for log in &tx.logs {
                            div style="border-bottom:1px solid var(--border-color);padding:12px 0;" {
                                div style="display:flex;gap:12px;align-items:baseline;margin-bottom:6px;" {
                                    span class="pill" { "#" (log.log_index) }
                                    strong { "Address: " }
                                    (render_address_link(&log.address, true))
                                }
                                @if let Some(name) = &log.decoded_name {
                                    div class="small" style="margin-bottom:6px;" {
                                        strong class="muted" { "Name: " }
                                        code { (name) }
                                    }
                                }
                                div class="small" {
                                    strong class="muted" { "Topics:" }
                                    @for (i, t) in log.topics.iter().enumerate() {
                                        div class="mono xsmall" style="margin:3px 0 3px 12px;" {
                                            span class="pill" style="margin-right:6px;" { (i) }
                                            (t.to_hex())
                                        }
                                    }
                                }
                                @if !log.data.is_empty() {
                                    div style="margin-top:8px;" {
                                        div class="xsmall muted" { "Data:" }
                                        div class="code-box" { "0x" (hex::encode(&log.data)) }
                                    }
                                }
                            }
                        }
                    }
                }
            } @else if active_tab == "traces" {
                div class="card" {
                    div class="card-header" {
                        span { "Execution Call Trace (via ethrex debug_traceTransaction)" }
                    }
                    div class="card-body" {
                        @if let Some(root) = trace {
                            (render_trace_tree(root, 0))
                        } @else {
                            p class="muted" {
                                (trace_err.unwrap_or("Trace unavailable from connected ethrex node."))
                            }
                        }
                    }
                }
            } @else if active_tab == "state" {
                div class="card" {
                    div class="card-header" { span { "Net Balance & Token Flow Summary" } }
                    div class="card-body" {
                        div class="kv-row" {
                            div class="kv-label" { "Sender ETH Delta:" }
                            div class="kv-val" {
                                span class="pill pill-fail" {
                                    "−" (format_eth(tx.value_wei.saturating_add(fee_wei))) " ETH"
                                }
                                " (Value + Gas Fee)"
                            }
                        }
                        @if let Some(to) = &tx.to && tx.value_wei > 0 {
                            div class="kv-row" {
                                div class="kv-label" { "Recipient ETH Delta:" }
                                div class="kv-val" {
                                    (render_address_link(to, false)) " "
                                    span class="pill pill-success" { "+" (format_eth(tx.value_wei)) " ETH" }
                                }
                            }
                        }
                        @if !tx.token_transfers.is_empty() {
                            div class="kv-sep" {}
                            h3 class="small muted" { "Token Transfers (" (tx.token_transfers.len()) ")" }
                            @for tt in &tx.token_transfers {
                                (render_inline_transfer(tt))
                            }
                        }
                    }
                }
            } @else {
                // Overview Tab (Exact Etherscan 2-column key-value layout)
                div class="card" {
                    div class="kv-list" {
                        div class="kv-row" {
                            div class="kv-label" { "Transaction Hash:" }
                            div class="kv-val mono" {
                                (tx.hash) " " (render_copy_btn(&tx.hash.to_hex()))
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { "Status:" }
                            div class="kv-val" {
                                @if tx.status {
                                    span class="pill pill-success" { "✓ Success" }
                                } @else {
                                    span class="pill pill-fail" { "✕ Fail" }
                                }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { "Block:" }
                            div class="kv-val" {
                                a href=(format!("/block/{}", tx.block_number)) { (tx.block_number) }
                                " "
                                span class="pill" { (format_u64_commas(confirmations)) " Block Confirmations" }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { "Timestamp:" }
                            div class="kv-val" {
                                (format_age(tx.timestamp)) " (" (format_utc_long(tx.timestamp)) ")"
                            }
                        }

                        @if let Some(action) = &tx.action_summary {
                            div class="kv-sep" {}
                            div class="kv-row" {
                                div class="kv-label" { "⚡ Transaction Action:" }
                                div class="kv-val" { strong { (action) } }
                            }
                        }

                        div class="kv-sep" {}
                        div class="kv-row" {
                            div class="kv-label" { "From:" }
                            div class="kv-val" { (render_address_link(&tx.from, true)) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { "Interacted With (To):" }
                            div class="kv-val" {
                                @if let Some(to) = &tx.to {
                                    (render_address_link(to, true))
                                } @else if let Some(created) = &tx.created_contract {
                                    span class="pill pill-success" { "Contract Created" } " "
                                    (render_address_link(created, true))
                                } @else {
                                    span class="pill" { "Contract Creation" }
                                }
                            }
                        }

                        @if !tx.token_transfers.is_empty() {
                            div class="kv-sep" {}
                            div class="kv-row" {
                                div class="kv-label" {
                                    "Tokens Transferred (" (tx.token_transfers.len()) "):"
                                }
                                div class="kv-val" {
                                    @for tt in &tx.token_transfers {
                                        (render_inline_transfer(tt))
                                    }
                                }
                            }
                        }

                        div class="kv-sep" {}
                        div class="kv-row" {
                            div class="kv-label" { "Value:" }
                            div class="kv-val" {
                                strong { (format_eth(tx.value_wei)) " ETH" }
                                " "
                                span class="pill" { (format_usd(tx.value_wei, stats.eth_price_usd)) }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { "Transaction Fee:" }
                            div class="kv-val" {
                                (format_eth(fee_wei)) " ETH "
                                span class="pill" { (format_usd(fee_wei, stats.eth_price_usd)) }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { "Gas Price:" }
                            div class="kv-val" {
                                (format_gwei(tx.effective_gas_price)) " Gwei "
                                span class="muted small" { "(" (format_eth(tx.effective_gas_price)) " ETH)" }
                            }
                        }

                        div class="kv-sep" {}
                        details open {
                            summary style="cursor:pointer;padding:8px 0;font-weight:600;color:var(--link-color);" {
                                "More Details"
                            }
                            div class="kv-row" {
                                div class="kv-label" { "Gas Limit & Usage by Txn:" }
                                div class="kv-val" {
                                    (format_u64_commas(tx.gas_limit)) " | "
                                    (format_u64_commas(tx.gas_used))
                                    @if tx.gas_limit > 0 {
                                        " (" (format!("{:.2}%", (tx.gas_used as f64 / tx.gas_limit as f64) * 100.0)) ")"
                                    }
                                }
                            }
                            div class="kv-row" {
                                div class="kv-label" { "Gas Fees:" }
                                div class="kv-val" {
                                    @if let Some(mf) = tx.max_fee_per_gas {
                                        span class="pill" { "Max: " (format_gwei(mf)) " Gwei" } " "
                                    }
                                    @if let Some(mp) = tx.max_priority_fee_per_gas {
                                        span class="pill" { "Max Priority: " (format_gwei(mp)) " Gwei" }
                                    }
                                }
                            }
                            div class="kv-row" {
                                div class="kv-label" { "Other Attributes:" }
                                div class="kv-val" {
                                    span class="pill" { "Txn Type: " (tx.tx_type) } " "
                                    span class="pill" { "Nonce: " (tx.nonce) } " "
                                    span class="pill" { "Position In Block: " (tx.tx_index) }
                                }
                            }
                            @if !tx.blob_versioned_hashes.is_empty() {
                                div class="kv-row" {
                                    div class="kv-label" { "Blob Versioned Hashes:" }
                                    div class="kv-val mono xsmall" {
                                        @for bh in &tx.blob_versioned_hashes {
                                            div { (bh.to_hex()) }
                                        }
                                    }
                                }
                            }
                            div class="kv-row" {
                                div class="kv-label" { "Input Data:" }
                                div class="kv-val" {
                                    @if tx.input.is_empty() {
                                        div class="code-box" { "0x" }
                                    } @else {
                                        div class="code-box" {
                                            @if let Some(sel) = selector_opt {
                                                "Function: " (tx.method_name) "\n"
                                                "MethodID: " (sel) "\n"
                                                @for (idx, word) in words.iter().enumerate() {
                                                    "[" (idx) "]: " (word) "\n"
                                                }
                                            } @else {
                                                "0x" (hex::encode(&tx.input))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };

    page_shell(&format!("Transaction {}", tx.hash.short()), stats, "txs", true, body)
}

fn render_inline_transfer(tt: &TokenTransfer) -> Markup {
    let token_info = lookup_known_token(&tt.token_address);
    let symbol = token_info
        .map(|t| t.symbol.as_str())
        .unwrap_or("TOKEN");
    let decimals = token_info.map(|t| t.decimals).unwrap_or(18);
    let amount = format_token_amount(&tt.amount_hex, decimals);

    html! {
        div class="small" style="padding:3px 0;" {
            "▸ "
            strong { "From " } (render_address_link(&tt.from, false))
            strong { " To " } (render_address_link(&tt.to, false))
            strong { " For " } (amount) " "
            a href=(format!("/token/{}", tt.token_address)) { (symbol) }
            " "
            span class="pill xsmall" { (tt.standard) }
        }
    }
}

fn render_trace_tree(node: &CallTrace, depth: usize) -> Markup {
    html! {
        div class=(if depth > 0 { "trace-node" } else { "" }) {
            div class="small" style="padding:4px 0;" {
                span class="pill" style="margin-right:6px;" { (node.call_type) }
                (render_address_link(&node.from, false))
                " → "
                @if let Some(to) = &node.to {
                    (render_address_link(to, false))
                } @else {
                    span class="muted" { "[CREATE]" }
                }
                @if node.value_wei > 0 {
                    " " span class="pill" { (format_eth_short(node.value_wei)) " ETH" }
                }
                " " span class="xsmall muted" { "gasUsed: " (format_u64_commas(node.gas_used)) }
                @if let Some(err) = &node.error {
                    " " span class="pill pill-fail" { (err) }
                }
            }
            @for child in &node.calls {
                (render_trace_tree(child, depth + 1))
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn address_page(
    stats: &ChainStats,
    address: Address,
    balance_wei: u128,
    nonce: u64,
    is_contract: bool,
    bytecode_len: usize,
    contract: Option<&ContractInfo>,
    txs: &PageResult<Transaction>,
    transfers: &PageResult<TokenTransfer>,
    active_tab: &str,
) -> HtmlPage {
    let checksum = address.to_checksum();
    let label = lookup_label(&address);

    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" {
                        (if is_contract { "Contract" } else { "Address" })
                        " "
                        span class="mono" style="font-size:0.95rem;font-weight:400;" { (checksum) }
                        (render_copy_btn(&checksum))
                    }
                    @if let Some(lbl) = label {
                        div style="margin-top:6px;display:flex;gap:6px;align-items:center;" {
                            span class=(if lbl.is_warning { "pill pill-fail" } else { "label-tag" }) {
                                (lbl.name)
                            }
                            span class="pill xsmall" { (lbl.category) }
                        }
                    }
                }
                a href=(format!("/export/address/{checksum}.csv")) class="icon-btn" {
                    "Download CSV"
                }
            }

            // 3-Column Etherscan Address Summary Grid
            div class="summary-grid-3" {
                div class="card card-body" {
                    div style="font-weight:600;margin-bottom:10px;" { "Overview" }
                    div class="stat-label" { "ETH Balance" }
                    div class="stat-value" style="margin-bottom:10px;" {
                        (format_eth(balance_wei)) " ETH"
                    }
                    div class="stat-label" { "ETH Value" }
                    div class="stat-value" {
                        (format_usd(balance_wei, stats.eth_price_usd))
                        " "
                        span class="xsmall muted" { "(@" (format!("${:.2}", stats.eth_price_usd)) "/ETH)" }
                    }
                }

                div class="card card-body" {
                    div style="font-weight:600;margin-bottom:10px;" { "More Info" }
                    div class="stat-label" { "Public Name Tag" }
                    div style="margin-bottom:10px;" {
                        @if let Some(lbl) = label {
                            span class="label-tag" { (lbl.name) }
                        } @else {
                            span class="muted small" { "Unlabeled (PR open labels in /labels)" }
                        }
                    }
                    div class="stat-label" { "Account Nonce / Type" }
                    div class="small" {
                        "Nonce: " strong { (nonce) } " • "
                        @if is_contract {
                            "Smart Contract (" (format_u64_commas(bytecode_len as u64)) " bytes)"
                        } @else {
                            "Externally Owned Account (EOA)"
                        }
                    }
                }

                div class="card card-body" {
                    div style="font-weight:600;margin-bottom:10px;" { "Activity & Verification" }
                    div class="stat-label" { "Indexed Activity" }
                    div class="small" style="margin-bottom:10px;" {
                        strong { (txs.total) } " Transactions • "
                        strong { (transfers.total) } " Token Transfers"
                    }
                    div class="stat-label" { "Token Tracker" }
                    div class="small" {
                        @if let Some(tok) = lookup_known_token(&address) {
                            a href=(format!("/token/{checksum}")) { (tok.name) " (" (tok.symbol) ")" }
                        } @else {
                            a href=(format!("/token/{checksum}")) { "View Token Page (if ERC-20/NFT)" }
                        }
                    }
                }
            }

            // Tab Strip
            div class="tabs" {
                a href=(format!("/address/{checksum}"))
                  class=(if active_tab == "txs" { "tab active" } else { "tab" }) {
                    "Transactions (" (txs.total) ")"
                }
                a href=(format!("/address/{checksum}?tab=tokentxns"))
                  class=(if active_tab == "tokentxns" { "tab active" } else { "tab" }) {
                    "Token Transfers (" (transfers.total) ")"
                }
                @if is_contract {
                    a href=(format!("/address/{checksum}?tab=code"))
                      class=(if active_tab == "code" { "tab active" } else { "tab" }) {
                        "Contract"
                        @if contract.map(|c| c.verified).unwrap_or(false) {
                            " ✓"
                        }
                    }
                }
            }

            @if active_tab == "tokentxns" {
                div class="card" {
                    div class="card-header" {
                        span class="small muted" { "Latest " (transfers.items.len()) " token transfers" }
                        (render_pager(&format!("/address/{checksum}?tab=tokentxns"), transfers.page, transfers.total_pages()))
                    }
                    (token_transfers_table(&transfers.items, Some(address)))
                }
            } @else if active_tab == "code" {
                div class="card card-body" {
                    @if let Some(c) = contract {
                        div style="margin-bottom:12px;" {
                            span class="pill pill-success" { "✓ Contract Source Code Verified" }
                            " " strong { (c.name) } " • Compiler: " (c.compiler_version)
                        }
                        div class="code-box" style="max-height:480px;" { (c.source_code) }
                    } @else {
                        p { "Contract bytecode (" (bytecode_len) " bytes) is deployed on-chain, but source code has not been verified yet." }
                        a href=(format!("/verifyContract?a={checksum}")) class="icon-btn" {
                            "Verify and Publish Source Code →"
                        }
                    }
                }
            } @else {
                div class="card" {
                    div class="card-header" {
                        span class="small muted" {
                            "Latest " (txs.items.len()) " from a total of " (txs.total) " indexed transactions"
                        }
                        (render_pager(&format!("/address/{checksum}"), txs.page, txs.total_pages()))
                    }
                    (tx_table(&txs.items, Some(address)))
                }
            }
        }
    };

    page_shell(&format!("Address {}", address.short()), stats, "txs", true, body)
}

pub fn token_transfers_table(
    transfers: &[TokenTransfer],
    perspective_addr: Option<Address>,
) -> Markup {
    html! {
        div class="table-wrap" {
            table class="data-table" {
                thead {
                    tr {
                        th { "Transaction Hash" }
                        th { "Block" }
                        th {
                            span class="age-toggle age-header-label" onclick="toggleAgeUtc()" { "Age" }
                        }
                        th { "From" }
                        th {}
                        th { "To" }
                        th { "Amount" }
                        th { "Token" }
                    }
                }
                tbody {
                    @if transfers.is_empty() {
                        tr {
                            td colspan="8" class="muted" style="text-align:center;padding:24px;" {
                                "No token transfers indexed yet."
                            }
                        }
                    }
                    @for t in transfers {
                        @let info = lookup_known_token(&t.token_address);
                        @let decimals = info.map(|i| i.decimals).unwrap_or(18);
                        @let symbol = info.map(|i| i.symbol.as_str()).unwrap_or("TOKEN");
                        tr {
                            td class="mono" {
                                a href=(format!("/tx/{}", t.tx_hash)) { (t.tx_hash.short()) }
                            }
                            td { a href=(format!("/block/{}", t.block_number)) { (t.block_number) } }
                            td {
                                span data-age=(format_age(t.timestamp)) data-utc=(format_utc(t.timestamp)) {
                                    (format_age(t.timestamp))
                                }
                            }
                            td { (render_address_link(&t.from, false)) }
                            td {
                                @if let Some(pa) = perspective_addr {
                                    @if t.from == pa {
                                        span class="pill pill-out pill-dir" { "OUT" }
                                    } @else {
                                        span class="pill pill-success pill-dir" { "IN" }
                                    }
                                } @else {
                                    span class="pill pill-success" { "→" }
                                }
                            }
                            td { (render_address_link(&t.to, false)) }
                            td { (format_token_amount(&t.amount_hex, decimals)) }
                            td {
                                a href=(format!("/token/{}", t.token_address)) { (symbol) }
                                " "
                                span class="pill xsmall" { (t.standard) }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn token_page(
    stats: &ChainStats,
    token_addr: Address,
    info: Option<&TokenInfo>,
    holder_filter: Option<Address>,
    transfers: &PageResult<TokenTransfer>,
) -> HtmlPage {
    let checksum = token_addr.to_checksum();
    let name = info.map(|i| i.name.as_str()).unwrap_or("ERC-20 Token");
    let symbol = info.map(|i| i.symbol.as_str()).unwrap_or("TOKEN");
    let decimals = info.map(|i| i.decimals).unwrap_or(18);

    let base_url = match holder_filter {
        Some(h) => format!("/token/{checksum}?a={}", h.to_checksum()),
        None => format!("/token/{checksum}"),
    };

    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" {
                    "Token " (name) " "
                    span class="muted" { "(" (symbol) ")" }
                }
                a href=(format!("/address/{checksum}")) class="icon-btn" { "View Contract →" }
            }

            div class="summary-grid-3" {
                div class="card card-body" {
                    div style="font-weight:600;margin-bottom:10px;" { "Overview" }
                    div class="stat-label" { "Symbol" }
                    div class="stat-value" style="margin-bottom:10px;" { (symbol) }
                    div class="stat-label" { "Indexed Transfers" }
                    div class="stat-value" { (format_u64_commas(transfers.total as u64)) }
                }
                div class="card card-body" {
                    div style="font-weight:600;margin-bottom:10px;" { "Contract Info" }
                    div class="stat-label" { "Token Contract" }
                    div class="mono small" style="margin-bottom:10px;" {
                        (render_address_link(&token_addr, true))
                    }
                    div class="stat-label" { "Decimals" }
                    div class="stat-value" { (decimals) }
                }
                div class="card card-body" {
                    div style="font-weight:600;margin-bottom:10px;" { "Filter by Holder" }
                    form action=(format!("/token/{checksum}")) method="get" style="display:flex;gap:6px;" {
                        input type="text" name="a" placeholder="0x holder address..."
                            value=(holder_filter.map(|h| h.to_checksum()).unwrap_or_default())
                            style="flex:1;padding:6px 8px;border:1px solid var(--border-strong);border-radius:6px;background:var(--bg-subtle);color:var(--text-primary);";
                        button type="submit" class="icon-btn" { "Filter" }
                    }
                }
            }

            @if let Some(holder) = holder_filter {
                div class="card card-body" style="margin-bottom:16px;border-left:4px solid #0784c3;" {
                    strong { "Filtered by Token Holder: " }
                    (render_address_link(&holder, true))
                    " • "
                    a href=(format!("/token/{checksum}")) { "Clear Filter" }
                }
            }

            div class="card" {
                div class="card-header" {
                    span { "Transfers" }
                    (render_pager(&base_url, transfers.page, transfers.total_pages()))
                }
                (token_transfers_table(&transfers.items, holder_filter))
            }
        }
    };

    page_shell(&format!("{name} ({symbol}) Token Tracker"), stats, "tokens", true, body)
}

pub fn tokens_list_page(stats: &ChainStats, tokens: &[TokenInfo]) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Token Tracker (ERC-20 / NFT)" }
            }
            div class="card" {
                div class="table-wrap" {
                    table class="data-table" {
                        thead {
                            tr {
                                th { "#" }
                                th { "Token" }
                                th { "Standard" }
                                th { "Contract" }
                                th { "Decimals" }
                                th { "Indexed Transfers" }
                            }
                        }
                        tbody {
                            @if tokens.is_empty() {
                                tr {
                                    td colspan="6" class="muted" style="text-align:center;padding:24px;" {
                                        "Tokens appear automatically as ethrex-scan indexes Transfer events."
                                    }
                                }
                            }
                            @for (i, t) in tokens.iter().enumerate() {
                                tr {
                                    td { (i + 1) }
                                    td {
                                        a href=(format!("/token/{}", t.address)) {
                                            strong { (t.name) } " (" (t.symbol) ")"
                                        }
                                    }
                                    td { span class="pill" { (t.standard) } }
                                    td { (render_address_link(&t.address, true)) }
                                    td { (t.decimals) }
                                    td { (format_u64_commas(t.transfers_count)) }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    page_shell("Token Tracker", stats, "tokens", true, body)
}

pub fn tokentxns_page(stats: &ChainStats, page: &PageResult<TokenTransfer>) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Token Transfers" }
                (render_pager("/tokentxns", page.page, page.total_pages()))
            }
            div class="card" {
                (token_transfers_table(&page.items, None))
            }
        }
    };
    page_shell("Token Transfers", stats, "tokentxns", true, body)
}

pub fn gas_tracker_page(stats: &ChainStats) -> HtmlPage {
    let base = stats.base_fee_wei;
    let prio = stats.priority_fee_wei.max(WEI_PER_GWEI / 10);
    let low = base.saturating_add(prio);
    let avg = base.saturating_add(prio.saturating_mul(2));
    let high = base.saturating_add(prio.saturating_mul(4));

    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Ethereum Gas Tracker" }
                span class="pill" { "Live from ethrex • Head #" (stats.head_block) }
            }
            div class="summary-grid-3" {
                div class="card card-body" style="text-align:center;" {
                    div class="stat-label" { "Low" }
                    div style="font-size:1.6rem;font-weight:700;color:#00a186;margin:6px 0;" {
                        (format_gwei(low)) " Gwei"
                    }
                    div class="small muted" {
                        "ETH Transfer (~21k gas): " (format_usd(low.saturating_mul(21_000), stats.eth_price_usd))
                    }
                }
                div class="card card-body" style="text-align:center;" {
                    div class="stat-label" { "Average" }
                    div style="font-size:1.6rem;font-weight:700;color:#0784c3;margin:6px 0;" {
                        (format_gwei(avg)) " Gwei"
                    }
                    div class="small muted" {
                        "ERC-20 Transfer (~65k gas): " (format_usd(avg.saturating_mul(65_000), stats.eth_price_usd))
                    }
                }
                div class="card card-body" style="text-align:center;" {
                    div class="stat-label" { "High" }
                    div style="font-size:1.6rem;font-weight:700;color:#dc3545;margin:6px 0;" {
                        (format_gwei(high)) " Gwei"
                    }
                    div class="small muted" {
                        "DEX Swap (~150k gas): " (format_usd(high.saturating_mul(150_000), stats.eth_price_usd))
                    }
                }
            }
            div class="card card-body" {
                div class="kv-row" {
                    div class="kv-label" { "Base Fee Per Gas:" }
                    div class="kv-val" { strong { (format_gwei(base)) " Gwei" } }
                }
                div class="kv-row" {
                    div class="kv-label" { "Priority Fee (Tip):" }
                    div class="kv-val" { strong { (format_gwei(prio)) " Gwei" } }
                }
                div class="kv-row" {
                    div class="kv-label" { "Blob Base Fee (EIP-4844):" }
                    div class="kv-val" { strong { (format_gwei(stats.blob_base_fee_wei)) " Gwei" } }
                }
            }
        }
    };
    page_shell("Ethereum Gas Tracker", stats, "gas", true, body)
}

pub fn verify_contract_page(stats: &ChainStats, prefill_addr: Option<&str>) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Verify & Publish Contract Source Code" }
            }
            div class="card card-body" style="max-width:760px;" {
                p class="muted small" {
                    "ethrex-scan supports Etherscan V2 compatible verification (`forge verify-contract`) and Sourcify v2 metadata imports."
                }
                div style="margin:14px 0;" {
                    div class="stat-label" { "Contract Address" }
                    input type="text" value=(prefill_addr.unwrap_or("")) placeholder="0x..."
                        style="width:100%;padding:8px 10px;border:1px solid var(--border-strong);border-radius:8px;background:var(--bg-subtle);color:var(--text-primary);";
                }
                div class="stat-label" { "CLI Verification Example (Foundry)" }
                div class="code-box" {
                    "forge verify-contract \\\n  --verifier custom \\\n  --verifier-url http://localhost:3000/v2/api \\\n  " (prefill_addr.unwrap_or("0xYourContractAddress")) " src/Contract.sol:MyContract"
                }
            }
        }
    };
    page_shell("Verify Contract", stats, "verify", true, body)
}

pub fn apis_page(stats: &ChainStats) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Developer APIs (Etherscan V1/V2 Drop-In Compatible)" }
            }
            div class="card card-body" {
                p { "Point any existing Etherscan client, Foundry, or Hardhat script at " code { "/v2/api" } " or " code { "/api" } " with zero API key paywalls." }
                h3 class="small" { "Supported Drop-In Endpoints" }
                div class="code-box" {
                    "GET /v2/api?module=account&action=balance&address=0xdAC17F958D2ee523a2206206994597C13D831ec7\n"
                    "GET /v2/api?module=account&action=txlist&address=0x...&page=1&offset=25\n"
                    "GET /v2/api?module=account&action=tokentx&address=0x...\n"
                    "GET /v2/api?module=block&action=getblockreward&blockno=21000000\n"
                    "GET /v2/api?module=gastracker&action=gasoracle\n"
                    "GET /v2/api?module=proxy&action=eth_blockNumber\n"
                    "GET /v2/api?module=proxy&action=eth_getBlockByNumber&tag=latest\n"
                    "GET /v2/api?module=proxy&action=eth_getTransactionByHash&txhash=0x..."
                }
                h3 class="small" style="margin-top:16px;" { "Modern REST & Live SSE Endpoints" }
                div class="code-box" {
                    "GET /api/v1/stats\n"
                    "GET /api/v1/blocks?page=1&limit=25\n"
                    "GET /api/v1/blocks/{number}\n"
                    "GET /api/v1/txs?page=1&limit=25\n"
                    "GET /api/v1/txs/{hash}\n"
                    "GET /api/v1/txs/{hash}/trace   # Live ethrex debug_traceTransaction\n"
                    "GET /api/v1/address/{address}\n"
                    "GET /events/live               # Server-Sent Events stream"
                }
            }
        }
    };
    page_shell("Developer APIs", stats, "apis", true, body)
}

pub fn not_found_page(stats: &ChainStats, query: &str) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="card card-body" style="margin-top:32px;text-align:center;padding:48px 24px;" {
                h1 class="page-title" style="justify-content:center;margin-bottom:10px;" { "Search Not Found" }
                p class="muted" {
                    "We could not find a block, transaction, address, or token matching: "
                    code { (query) }
                }
                a href="/" class="icon-btn" style="margin-top:12px;" { "Back to Home" }
            }
        }
    };
    page_shell("Not Found", stats, "", true, body)
}
