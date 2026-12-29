use crate::execution::{ExecutionView, call_tree, state_changes};
use crate::highlight::highlight_solidity;
use crate::layout::{
    HtmlPage, address_avatar, help_q, icon_block, icon_bolt, icon_eth, icon_eye, icon_flame,
    icon_search, icon_tx, method_pill_class, page_shell, render_address_link,
    render_address_link_subtle, render_copy_btn, render_pager, render_sparkline_svg,
};
use ethrex_scan_client::ConsensusBlockInfo;
use ethrex_scan_debugger::{AccountBalanceChange, TokenUnit, TokenUnits};
use ethrex_scan_decoder::{
    AbiFunction, DecodedCalldata, parse_abi_functions, split_calldata_words,
};
use ethrex_scan_primitives::{
    Address, Block, ChainStats, ContractInfo, ForkedBlock, H256, InternalTx, TokenHolder,
    TokenInfo, TokenStandard, TokenTransfer, Transaction, format_age, format_eth, format_eth_short,
    format_gwei, format_price_usd, format_token_amount, format_token_units, format_u64_commas,
    format_usd, format_utc, format_utc_long, lookup_known_token, lookup_label_record,
};
use ethrex_scan_storage::PageResult;
use maud::{Markup, PreEscaped, html};

pub fn home_page(stats: &ChainStats, blocks: &[Block], txs: &[Transaction]) -> HtmlPage {
    let body = html! {
        // Flat Editorial Command Header (Original Monochrome + Emerald identity)
        section class="cmd-header" {
            div class="container" {
                div class="cmd-top" {
                    div {
                        h1 class="cmd-title" { "Ethereum Explorer" }
                        div class="cmd-subtitle" {
                            "Open-source, ad-free execution & consensus telemetry powered by ethrex + ethlambda"
                        }
                    }
                    @if stats.index_error.is_none() {
                        span id="live-feed-indicator" class="pill pill-success" {
                            span class="pulse-dot" {}
                            "Live • #" (format_u64_commas(stats.head_block))
                        }
                    } @else {
                        span class="pill pill-fail" { "Stopped • #" (format_u64_commas(stats.head_block)) }
                    }
                }
                form class="cmd-search" action="/search" method="get" {
                    select name="filter" aria-label="Filter" {
                        option value="all" { "All" }
                        option value="address" { "Address" }
                        option value="tx" { "Txn Hash" }
                        option value="block" { "Block" }
                        option value="token" { "Token" }
                    }
                    input type="text" name="q" placeholder="Search by Address / Txn Hash / Block / Token / Symbol..." autocomplete="off";
                    span class="cmd-kbd" { "⌘K" }
                    button type="submit" aria-label="Search" {
                        (icon_search())
                        span { "Search" }
                    }
                }
                div class="cmd-chips" {
                    span class="mono xsmall" { "QUICK:" }
                    @if stats.chain_id == 1 {
                        a href="/token/0xdAC17F958D2ee523a2206206994597C13D831ec7" class="hero-chip" { "USDT" }
                        a href="/token/0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48" class="hero-chip" { "USDC" }
                        a href="/address/0x3fC91A3afd70395Cd496C647d5a6CC9D4B2b7FAD" class="hero-chip" { "Uniswap Router" }
                    }
                    a href="/gastracker" class="hero-chip" { "Gas Tracker" }
                    a href="/beacon" class="hero-chip" { "Beacon Consensus" }
                    a href="/apis" class="hero-chip" { "Etherscan V2 API" }
                }
            }
        }

        div class="container" {
            // Modular 4-Cell Bento Metrics Strip (Zero Overlapping Hero Card)
            div class="bento-strip" {
                div class="bento-cell" {
                    div class="bento-top" {
                        span class="stat-label" { "Ether Price" }
                        @if let Some(change) = stats.eth_change_24h_pct {
                            span class="pill pill-success" { (format!("{change:+.2}%")) }
                        }
                    }
                    div class="bento-big" {
                        @match stats.eth_price_usd {
                            Some(price) => (format_price_usd(price)),
                            None => span class="muted" { "—" },
                        }
                    }
                    div class="bento-meta" {
                        span { "Med Gas" }
                        a href="/gastracker" style="font-weight:600;" { (format_gwei(stats.base_fee_wei)) " Gwei" }
                    }
                }

                div class="bento-cell" {
                    div class="bento-top" {
                        span class="stat-label" { "Throughput" }
                        span class="pill" { (format!("{:.1} TPS", stats.tps)) }
                    }
                    div class="bento-big" {
                        a href="/txs" style="color:var(--text-primary);" { (format_u64_commas(stats.indexed_txs)) }
                        span class="small muted" style="font-weight:400;" { " txns" }
                    }
                    div class="bento-meta" {
                        span { "Indexed Blocks" }
                        a href="/blocks" style="font-weight:600;" { (format_u64_commas(stats.indexed_blocks)) }
                    }
                }

                div class="bento-cell" {
                    div class="bento-top" {
                        span class="stat-label" { "Finalized Block" }
                        @if let Some(beacon) = &stats.beacon {
                            a href="/beacon" class="pill" { "Epoch " (format_u64_commas(beacon.head_epoch)) }
                        }
                    }
                    div class="bento-big" {
                        @match stats.finalized_block {
                            Some(number) => a href=(format!("/block/{number}")) style="color:var(--text-primary);" {
                                "#" (format_u64_commas(number))
                            },
                            None => span class="muted" { "—" },
                        }
                    }
                    div class="bento-meta" {
                        @if let Some(number) = stats.safe_block {
                            span { "Safe #" (format_u64_commas(number)) }
                        }
                        @if let Some(beacon) = &stats.beacon {
                            span { "Slot " (format_u64_commas(beacon.head_slot)) }
                        }
                    }
                }

                div class="bento-cell" {
                    div class="bento-top" {
                        span class="stat-label" { "Indexed Daily Txns" }
                        span class="xsmall muted mono" { (stats.network_name) }
                    }
                    (render_sparkline_svg(&stats.daily_tx_history))
                }
            }

            // 50/50 Latest Blocks + Latest Transactions
            div class="feed-grid" {
                div class="card" {
                    div class="card-header" {
                        span { "Latest Blocks" }
                        @if let Some(beacon) = &stats.beacon {
                            a href="/beacon" class="xsmall muted" { "Slot #" (format_u64_commas(beacon.head_slot)) }
                        }
                    }
                    div {
                        @if blocks.is_empty() {
                            div class="card-body muted small" {
                                "Waiting for blocks from ethrex (EL) + ethlambda (CL)... Start your local stack with "
                                code { "docker compose up -d" } " or pass " code { "--ethrex-rpc" } "."
                            }
                        } @else {
                            @for b in blocks {
                                div class="feed-row" {
                                    div class="feed-icon feed-icon-block" { (icon_block()) }
                                    div {
                                        div style="font-weight:600;" {
                                            a href=(format!("/block/{}", b.number)) { (b.number) }
                                        }
                                        div class="xsmall muted" { (format_age(b.timestamp)) }
                                    }
                                    div {
                                        div class="small" {
                                            span class="muted" { "Fee Recipient " }
                                            (render_address_link_subtle(&b.miner, false))
                                        }
                                        div class="xsmall muted" {
                                            a href=(format!("/txs?block={}", b.number)) class="addr-ink" {
                                                (b.tx_count) " txns"
                                            }
                                        }
                                    }
                                    div {
                                        span class="pill feed-eth-pill" title="Block Reward" { (format_eth_short(b.reward_wei())) " ETH" }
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
                                "No transactions indexed yet. Once ethrex streams blocks, live decoded transactions appear here."
                            }
                        } @else {
                            @for tx in txs {
                                div class="feed-row" {
                                    div class="feed-icon" { (icon_tx()) }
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
                                            span class="muted" { "From " }
                                            (render_address_link_subtle(&tx.from, false))
                                        }
                                        div class="small" style="display:flex;align-items:center;gap:6px;flex-wrap:wrap;" {
                                            @if let Some(to) = &tx.to {
                                                span {
                                                    span class="muted" { "To " }
                                                    (render_address_link_subtle(to, false))
                                                }
                                            } @else {
                                                span class="pill pill-success" { "Contract Creation" }
                                            }
                                            span class=(method_pill_class(&tx.method_name)) style="padding:1px 6px;font-size:0.68rem;" {
                                                (tx.method_name)
                                            }
                                        }
                                    }
                                    div {
                                        span class="pill feed-eth-pill" title="Amount" { (format_eth_short(tx.value_wei)) " ETH" }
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
                (render_pager("/blocks", page))
            }
            div class="card" {
                div class="card-header" {
                    span class="small muted" {
                        "Indexed blocks: " (page.total_text())
                    }
                    span class="xsmall muted" { "Click 'Age' to toggle UTC timestamps" }
                }
                div class="table-wrap" {
                    table class="data-table" {
                        thead {
                            tr {
                                th { "Block" }
                                th {
                                    span class="col-toggle age-header-label" onclick="toggleAgeUtc()" { "Age" }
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
                                    @let pct = b.gas_used_pct();
                                    @let pcls = if pct < 50.0 { "progress progress-low" } else if pct < 85.0 { "progress progress-mid" } else { "progress progress-high" };
                                    td {
                                        (format_u64_commas(b.gas_used))
                                        " "
                                        span class="xsmall muted" { "(" (format!("{pct:.1}%")) ")" }
                                        span class=(pcls) {
                                            span style=(format!("width:{:.0}%", pct.min(100.0))) {}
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

pub fn block_detail_page(
    stats: &ChainStats,
    block: &Block,
    active_tab: &str,
    consensus: Option<&ConsensusBlockInfo>,
) -> HtmlPage {
    let reached = |tag: Option<u64>| tag.is_some_and(|number| block.number <= number);
    let status = if stats.finalized_block.is_none() && stats.safe_block.is_none() {
        ("Finality unknown", "pill")
    } else if reached(stats.finalized_block) {
        ("Finalized", "pill pill-success")
    } else if reached(stats.safe_block) {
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

            // Exact Etherscan Block Tabs + ethlambda Consensus Info
            div class="tabs" {
                a href=(format!("/block/{}", block.number))
                  class=(if active_tab == "overview" { "tab active" } else { "tab" }) { "Overview" }
                a href=(format!("/block/{}?tab=consensus", block.number))
                  class=(if active_tab == "consensus" { "tab active" } else { "tab" }) { "Consensus Info (ethlambda)" }
                a href=(format!("/block/{}?tab=blobs", block.number))
                  class=(if active_tab == "blobs" { "tab active" } else { "tab" }) { "MEV & Blob Info" }
            }

            @if active_tab == "consensus" {
                div class="card" {
                    div class="kv-list" {
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Consensus client serving Beacon Chain data")) "Consensus Client:" }
                            div class="kv-val" {
                                @if let Some(beacon) = &stats.beacon {
                                    strong { (beacon.client_version) }
                                    " "
                                    span class="pill pill-success" { "Connected" }
                                } @else {
                                    span class="pill" { "Not connected (set --ethlambda-beacon)" }
                                }
                            }
                        }
                        @if let Some(beacon) = &stats.beacon {
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Latest finalized epoch verified by ethlambda")) "Finalized / Justified Epoch:" }
                            div class="kv-val" {
                                "Finalized Epoch " strong { (beacon.finalized_epoch) }
                                " • Justified Epoch " strong { (beacon.justified_epoch) }
                            }
                        }
                        }
                        @if let Some(c) = consensus {
                            div class="kv-sep" {}
                            div class="kv-row" {
                                div class="kv-label" { (help_q("Latest Beacon Chain slot reported by ethlambda")) "Head Slot / Epoch:" }
                                div class="kv-val" { "Slot " strong { (c.slot) } " (Epoch " (c.epoch) ")" }
                            }
                            div class="kv-row" {
                                div class="kv-label" { (help_q("Validator index that proposed this beacon block")) "Proposer Index:" }
                                div class="kv-val" { (c.proposer_index) }
                            }
                            div class="kv-row" {
                                div class="kv-label" { (help_q("Beacon block root hash")) "Beacon Block Root:" }
                                div class="kv-val mono" { (c.block_root) }
                            }
                            div class="kv-row" {
                                div class="kv-label" { (help_q("Beacon state root hash")) "Beacon State Root:" }
                                div class="kv-val mono" { (c.state_root) }
                            }
                        }
                    }
                }
            } @else if active_tab == "blobs" {
                div class="card" {
                    div class="kv-list" {
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Block builder / fee recipient receiving priority fees")) "Builder / Fee Recipient:" }
                            div class="kv-val" { (render_address_link(&block.miner, true)) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Total priority fees earned by the builder after EIP-1559 burn")) "Proposer Fee Reward:" }
                            div class="kv-val" { strong { (format_eth(block.reward_wei())) " ETH" } }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Total EIP-4844 blob gas consumed in this block")) "Blob Gas Used:" }
                            div class="kv-val" { (format_u64_commas(block.blob_gas_used.unwrap_or(0))) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Excess blob gas carried forward for EIP-4844 fee pricing")) "Excess Blob Gas:" }
                            div class="kv-val" { (format_u64_commas(block.excess_blob_gas.unwrap_or(0))) }
                        }
                    }
                }
            } @else {
                div class="card" {
                    div class="kv-list" {
                        div class="kv-row" {
                            div class="kv-label" { (help_q("The block number / length of the blockchain")) "Block Height:" }
                            div class="kv-val" { strong { (block.number) } }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Finality as reported by the safe and finalized blocks of the execution node")) "Status:" }
                            div class="kv-val" { span class=(status.1) { (status.0) } }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("The date and time at which this block was proposed")) "Timestamp:" }
                            div class="kv-val" {
                                (format_age(block.timestamp)) " (" (format_utc_long(block.timestamp)) ")"
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("The number of transactions included in this block")) "Transactions:" }
                            div class="kv-val" {
                                a href=(format!("/txs?block={}", block.number)) {
                                    (block.tx_count) " transactions"
                                }
                                " in this block"
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Consensus layer validator withdrawals processed in this block")) "Withdrawals:" }
                            div class="kv-val" { (block.withdrawals_count) " withdrawals in this block" }
                        }
                        div class="kv-sep" {}
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Address receiving priority fees from transactions in this block")) "Fee Recipient:" }
                            div class="kv-val" { (render_address_link(&block.miner, true)) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Total transaction fees minus EIP-1559 burnt base fees")) "Block Reward:" }
                            div class="kv-val" {
                                (format_eth(block.reward_wei())) " ETH "
                                span class="small muted" {
                                    "(Fees: " (format_eth(block.total_fees_wei)) " − Burnt: " (format_eth(block.burnt_fees_wei)) ")"
                                }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Block size in bytes")) "Size:" }
                            div class="kv-val" { (format_u64_commas(block.size)) " bytes" }
                        }
                        div class="kv-sep" {}
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Total gas used by all transactions in this block")) "Gas Used:" }
                            div class="kv-val" {
                                (format_u64_commas(block.gas_used)) " (" (format!("{:.2}%", block.gas_used_pct())) ")"
                                span class="progress" {
                                    span style=(format!("width:{:.0}%", block.gas_used_pct().min(100.0))) {}
                                }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Maximum gas permitted in this block")) "Gas Limit:" }
                            div class="kv-val" { (format_u64_commas(block.gas_limit)) }
                        }
                        @if let Some(bf) = block.base_fee_per_gas {
                            div class="kv-row" {
                                div class="kv-label" { (help_q("EIP-1559 base fee burned per unit of gas")) "Base Fee Per Gas:" }
                                div class="kv-val" {
                                    (format_eth(bf)) " ETH (" (format_gwei(bf)) " Gwei)"
                                }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Total ETH permanently burned by EIP-1559 in this block")) "Burnt Fees:" }
                            div class="kv-val" style="display:flex;align-items:center;gap:5px;" {
                                (icon_flame()) (format_eth(block.burnt_fees_wei)) " ETH"
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Arbitrary extra data attached by the block builder")) "Extra Data:" }
                            div class="kv-val" {
                                (block.extra_data_utf8())
                                " "
                                span class="mono muted xsmall" { "(0x" (hex::encode(&block.extra_data)) ")" }
                            }
                        }
                        div class="kv-sep" {}
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Keccak-256 hash of the block header")) "Hash:" }
                            div class="kv-val mono" { (block.hash) " " (render_copy_btn(&block.hash.to_hex())) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Hash of the parent block")) "Parent Hash:" }
                            div class="kv-val mono" {
                                a href=(format!("/block/{}", block.number.saturating_sub(1))) { (block.parent_hash) }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Root hash of the execution state trie")) "StateRoot:" }
                            div class="kv-val mono" { (block.state_root) }
                        }
                    }
                }
            }
        }
    };

    page_shell(
        &format!("Block #{}", block.number),
        stats,
        "blocks",
        true,
        body,
    )
}

pub fn tx_table(txs: &[Transaction], perspective_addr: Option<Address>) -> Markup {
    html! {
        div class="table-wrap" {
            table class="data-table" {
                thead {
                    tr {
                        th style="width:36px;" { (help_q("See preview of the transaction details")) }
                        th { "Transaction Hash" }
                        th { "Method " (help_q("Function executed based on decoded input data")) }
                        th { "Block" }
                        th {
                            span class="col-toggle age-header-label" onclick="toggleAgeUtc()" { "Age" }
                        }
                        th { "From" }
                        th {}
                        th { "To" }
                        th { "Amount" }
                        th {
                            span class="col-toggle fee-header-label" onclick="toggleFeeGas()" { "Txn Fee" }
                        }
                    }
                }
                tbody {
                    @if txs.is_empty() {
                        tr {
                            td colspan="10" class="muted" style="text-align:center;padding:24px;" {
                                "No matching transactions indexed yet."
                            }
                        }
                    }
                    @for tx in txs {
                        @let fee_str = format_eth_short(tx.fee_wei());
                        @let gas_str = format!("{} / {}", format_u64_commas(tx.gas_used), format_u64_commas(tx.gas_limit));
                        @let gp_str = format!("{} Gwei", format_gwei(tx.effective_gas_price));
                        tr {
                            td {
                                button type="button" class="preview-btn" title="Quick Preview"
                                    onclick="showTxPreview(this)"
                                    data-hash=(tx.hash.to_hex())
                                    data-status=(tx.status_label())
                                    data-method=(tx.method_name)
                                    data-fee=(fee_str)
                                    data-gas=(gas_str)
                                    data-nonce=(tx.nonce)
                                    data-pos=(tx.tx_index)
                                    data-action=(tx.action_summary.as_deref().unwrap_or(""))
                                { (icon_eye()) }
                            }
                            td class="mono" {
                                @if tx.failed() {
                                    span class="pill pill-fail" style="margin-right:4px;" title="Reverted" { "!" }
                                }
                                a href=(format!("/tx/{}", tx.hash)) title=(tx.hash.to_hex()) {
                                    (tx.hash.short())
                                }
                            }
                            td {
                                span class=(method_pill_class(&tx.method_name)) title=(tx.method_name) { (tx.method_name) }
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
                            td class="muted small" {
                                span data-fee=(fee_str) data-gasprice=(gp_str) { (fee_str) }
                            }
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
    address_filter: Option<Address>,
    from_node: bool,
) -> HtmlPage {
    let filters: Vec<String> = block_filter
        .map(|b| format!("block={b}"))
        .into_iter()
        .chain(address_filter.map(|a| format!("a={}", a.to_checksum())))
        .collect();
    let base_url = match filters.is_empty() {
        true => "/txs".to_string(),
        false => format!("/txs?{}", filters.join("&")),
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
                (render_pager(&base_url, page))
            }
            div class="card" {
                div class="card-header" {
                    span class="small muted" {
                        @if from_node {
                            (if address_filter.is_some() { "Matching transactions" } else { "Transactions" }) " in this block: " (page.total_text())
                            ". It is not indexed, so they come from the node and are missing in lists of accounts."
                        } @else {
                            "Indexed transactions: " (page.total_text())
                        }
                    }
                    span class="xsmall muted" { "Click 'Age' or 'Txn Fee' headers to toggle units" }
                }
                (tx_table(&page.items, None))
            }
        }
    };
    page_shell("Transactions", stats, "txs", true, body)
}

#[allow(clippy::too_many_arguments)]
pub fn tx_detail_page(
    stats: &ChainStats,
    tx: &Transaction,
    active_tab: &str,
    decoded_input: Option<&DecodedCalldata>,
    balance_changes: &[AccountBalanceChange],
    units: &TokenUnits,
    internal_txs: &PageResult<InternalTx>,
    execution: &ExecutionView,
) -> HtmlPage {
    let confirmations = stats.head_block.saturating_sub(tx.block_number);
    let fee_wei = tx.fee_wei();
    let (selector_opt, words) = split_calldata_words(&tx.input);
    let raw_hex = format!("0x{}", hex::encode(&tx.input));
    let utf8_view: String = String::from_utf8_lossy(&tx.input)
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' || c == '\n' {
                c
            } else {
                '.'
            }
        })
        .collect();

    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Transaction Details" }
                a href=(format!("/simulate?tx={}", tx.hash)) class="icon-btn" {
                    (icon_bolt())
                    span { "Simulate / Replay Tx →" }
                }
            }

            div class="tabs" {
                a href=(format!("/tx/{}", tx.hash))
                  class=(if active_tab == "overview" { "tab active" } else { "tab" }) { "Overview" }
                a href=(format!("/tx/{}?tab=internaltx", tx.hash))
                  class=(if active_tab == "internaltx" { "tab active" } else { "tab" }) {
                    "Internal Txns"
                    @if !internal_txs.items.is_empty() { " (" (internal_txs.total_text()) ")" }
                }
                a href=(format!("/tx/{}?tab=logs", tx.hash))
                  class=(if active_tab == "logs" { "tab active" } else { "tab" }) {
                    "Logs (" (tx.logs.len()) ")"
                }
                a href=(format!("/tx/{}?tab=state", tx.hash))
                  class=(if active_tab == "state" { "tab active" } else { "tab" }) {
                    "State"
                }
                a href=(format!("/tx/{}?tab=traces", tx.hash))
                  class=(if active_tab == "traces" { "tab active" } else { "tab" }) {
                    "Call Trace (ethrex)"
                }
            }

            @if active_tab == "internaltx" {
                div class="card" {
                    div class="card-header" {
                        span { "Contract Internal Transactions" }
                        @if internal_txs.has_more {
                            span class="xsmall muted" {
                                "Showing the first " (internal_txs.items.len()) " of " (internal_txs.total_text())
                            }
                        }
                    }
                    (internal_txs_table(&internal_txs.items))
                }
            } @else if active_tab == "logs" {
                div class="card" {
                    div class="card-header" {
                        span { "Transaction Receipt Event Logs (" (tx.logs.len()) ")" }
                    }
                    div class="card-body" {
                        @if tx.logs.is_empty() {
                            p class="muted" { "No event logs emitted by this transaction." }
                        }
                        @for (idx, log) in tx.logs.iter().enumerate() {
                            div style="border-bottom:1px solid var(--border-color);padding:12px 0;" {
                                div style="display:flex;gap:12px;align-items:baseline;margin-bottom:6px;" {
                                    span class="pill" { (log.log_index) }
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
                                            @if i > 0 && t.0[..12] == [0u8; 12] && t.0[12..] != [0u8; 20] {
                                                " → " (render_address_link(&t.as_address(), false))
                                            }
                                        }
                                    }
                                }
                                @if !log.data.is_empty() {
                                    @let data_hex = format!("0x{}", hex::encode(&log.data));
                                    @let dec_preview = log.data.chunks(32).enumerate().map(|(ci, ch)| {
                                        let hx = hex::encode(ch);
                                        format!("[{ci}]: {}", format_token_amount(&hx, 0))
                                    }).collect::<Vec<_>>().join("\n");
                                    div style="margin-top:8px;" {
                                        div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:4px;" {
                                            span class="xsmall muted" { "Data:" }
                                            button type="button" class="icon-btn" style="height:24px;font-size:0.72rem;"
                                                onclick=(format!("toggleLogData(this, {idx})")) { "Dec" }
                                        }
                                        div id=(format!("log-hex-{idx}")) class="code-box" { (data_hex) }
                                        div id=(format!("log-dec-{idx}")) class="code-box" style="display:none;" { (dec_preview) }
                                    }
                                }
                            }
                        }
                    }
                }
            } @else if active_tab == "traces" {
                div class="card" {
                    div class="card-header" {
                        span { "Decoded Call Tree" }
                        span class="xsmall muted" { "Re-executed by the node" }
                    }
                    div class="card-body" {
                        @match &execution.trace {
                            Some(Ok(root)) => (call_tree(root, &execution.functions)),
                            Some(Err(err)) => p class="muted" { "The node could not trace this transaction: " (err) },
                            None => {},
                        }
                    }
                }
            } @else if active_tab == "state" {
                div class="card" {
                    div class="card-header" {
                        span { "Net Balance Changes Matrix (" (balance_changes.len()) " accounts)" }
                        span class="xsmall muted" { "Token amounts are from transfer events, without ERC-1155 batches" }
                    }
                    @if let Some(Err(err)) = &execution.state_diff {
                        div class="card-body muted small" {
                            "Ether changes are estimated from the value and the fee. Ether moved by contracts is missing, because the node could not trace this transaction: " (err)
                        }
                    }
                    div class="table-wrap" {
                        table class="data-table" {
                            thead {
                                tr {
                                    th { "Account" }
                                    th { "Role" }
                                    th { "Net Asset Changes" }
                                }
                            }
                            tbody {
                                @if balance_changes.is_empty() {
                                    tr {
                                        td colspan="3" class="muted" style="text-align:center;padding:24px;" {
                                            "No net balance changes recorded."
                                        }
                                    }
                                }
                                @for chg in balance_changes {
                                    tr {
                                        td { (render_address_link(&chg.address, true)) }
                                        td {
                                            @if let Some(role) = &chg.role_hint {
                                                span class="pill" { (role) }
                                            } @else {
                                                span class="muted xsmall" { "Participant" }
                                            }
                                        }
                                        td style="white-space:normal;" {
                                            div style="display:flex;flex-wrap:wrap;gap:6px;" {
                                                @for d in &chg.deltas {
                                                    @let cls = if d.is_positive { "pill pill-success" } else { "pill pill-fail" };
                                                    @let sign = if d.is_positive { "+" } else { "−" };
                                                    span class=(cls) {
                                                        (sign) (d.formatted_amount) " "
                                                        @if let Some(taddr) = &d.token_address {
                                                            a href=(format!("/token/{}", taddr.to_checksum())) style="color:inherit;text-decoration:underline;" {
                                                                (d.symbol)
                                                            }
                                                        } @else {
                                                            (d.symbol)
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
                }
                @if let Some(Ok(diff)) = &execution.state_diff {
                    (state_changes(diff))
                }
            } @else {
                div class="card" {
                    div class="kv-list" {
                        div class="kv-row" {
                            div class="kv-label" { (help_q("A TxHash is a unique 66-character identifier generated on execution")) "Transaction Hash:" }
                            div class="kv-val mono" { (tx.hash) " " (render_copy_btn(&tx.hash.to_hex())) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("The execution status of the transaction")) "Status:" }
                            div class="kv-val" {
                                @match tx.status {
                                    Some(true) => span class="pill pill-success" { "✓ Success" },
                                    Some(false) => span class="pill pill-fail" { "✕ Fail" },
                                    None => span class="pill" { "Unknown (receipts had no status before Byzantium)" },
                                }
                                @if let Some(failure) = &execution.failure {
                                    " " code { (failure.reason) }
                                    @if let Some(contract) = &failure.same_error_in {
                                        " " span class="muted small" { "The last call failed with the same error in " }
                                        (render_address_link(contract, false))
                                    }
                                }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Number of the block in which this transaction was included")) "Block:" }
                            div class="kv-val" {
                                a href=(format!("/block/{}", tx.block_number)) { (tx.block_number) }
                                " "
                                span class="pill" { (format_u64_commas(confirmations)) " Block Confirmations" }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("The date and time at which this transaction was validated")) "Timestamp:" }
                            div class="kv-val" {
                                (format_age(tx.timestamp)) " (" (format_utc_long(tx.timestamp)) ")"
                            }
                        }

                        @if let Some(action) = &tx.action_summary {
                            div class="kv-sep" {}
                            div class="kv-row" {
                                div class="kv-label" { (help_q("Highlighted summary of what this transaction did")) "Transaction Action:" }
                                div class="kv-val" {
                                    div class="action-banner" {
                                        span style="color:var(--accent);display:inline-flex;" { (icon_bolt()) }
                                        span { (action) }
                                    }
                                }
                            }
                        }

                        div class="kv-sep" {}
                        div class="kv-row" {
                            div class="kv-label" { (help_q("The sending party of the transaction")) "From:" }
                            div class="kv-val" { (render_address_link(&tx.from, true)) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("The receiving party or smart contract interacted with")) "Interacted With (To):" }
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

                        @if !tx.authorization_list.is_empty() {
                            div class="kv-sep" {}
                            div class="kv-row" {
                                div class="kv-label" {
                                    (help_q("EIP-7702 Set-Code delegations authorized in this Type 4 Pectra transaction"))
                                    "EIP-7702 Authorizations (" (tx.authorization_list.len()) "):"
                                }
                                div class="kv-val" {
                                    div class="table-wrap" {
                                        table class="data-table" {
                                            thead {
                                                tr {
                                                    th { "#" }
                                                    th { "Chain ID" }
                                                    th { "Delegated Code Address" }
                                                    th { "Nonce" }
                                                }
                                            }
                                            tbody {
                                                @for (idx, auth) in tx.authorization_list.iter().enumerate() {
                                                    tr {
                                                        td class="mono muted" { (idx) }
                                                        td class="mono" { (auth.chain_id) }
                                                        td { (render_address_link(&auth.address, true)) }
                                                        td class="mono" { (auth.nonce) }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        @if !tx.token_transfers.is_empty() {
                            div class="kv-sep" {}
                            div class="kv-row" {
                                div class="kv-label" {
                                    (help_q("List of ERC-20 / ERC-721 / ERC-1155 tokens transferred in this tx"))
                                    "Tokens Transferred (" (tx.token_transfers.len()) "):"
                                }
                                div class="kv-val" {
                                    @for tt in &tx.token_transfers {
                                        (render_inline_transfer(tt, units))
                                    }
                                }
                            }
                        }

                        div class="kv-sep" {}
                        div class="kv-row" {
                            div class="kv-label" { (help_q("The ETH value transacted")) "Value:" }
                            div class="kv-val" {
                                strong { (format_eth(tx.value_wei)) " ETH" }
                                " "
                                @if let Some(usd) = format_usd(tx.value_wei, stats.eth_price_usd) { span class="pill" { (usd) } }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Amount paid to process the transaction (Gas Used * Effective Gas Price)")) "Transaction Fee:" }
                            div class="kv-val" {
                                (format_eth(fee_wei)) " ETH "
                                @if let Some(usd) = format_usd(fee_wei, stats.eth_price_usd) { span class="pill" { (usd) } }
                            }
                        }
                        div class="kv-row" {
                            div class="kv-label" { (help_q("Cost per unit of gas specified for the transaction")) "Gas Price:" }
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
                                div class="kv-label" { (help_q("Maximum gas allocated vs actual gas consumed")) "Gas Limit & Usage by Txn:" }
                                div class="kv-val" {
                                    (format_u64_commas(tx.gas_limit)) " | "
                                    (format_u64_commas(tx.gas_used))
                                    @if tx.gas_limit > 0 {
                                        " (" (format!("{:.2}%", (tx.gas_used as f64 / tx.gas_limit as f64) * 100.0)) ")"
                                    }
                                }
                            }
                            div class="kv-row" {
                                div class="kv-label" { (help_q("EIP-1559 fee parameters")) "Gas Fees:" }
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
                                div class="kv-label" { (help_q("Transaction type, sender nonce, and position in block")) "Other Attributes:" }
                                div class="kv-val" {
                                    span class="pill" {
                                        "Txn Type: " (tx.tx_type)
                                        (match tx.tx_type {
                                            0 => " (Legacy)",
                                            1 => " (EIP-2930)",
                                            2 => " (EIP-1559)",
                                            3 => " (EIP-4844 Blob)",
                                            4 => " (EIP-7702 Set-Code)",
                                            _ => "",
                                        })
                                    } " "
                                    span class="pill" { "Nonce: " (tx.nonce) } " "
                                    span class="pill" { "Position In Block: " (tx.tx_index) }
                                }
                            }
                            @if !tx.blob_versioned_hashes.is_empty() {
                                div class="kv-row" {
                                    div class="kv-label" { (help_q("EIP-4844 versioned hashes committed by this blob tx")) "Blob Versioned Hashes:" }
                                    div class="kv-val mono xsmall" {
                                        @for bh in &tx.blob_versioned_hashes {
                                            div { (bh.to_hex()) }
                                        }
                                    }
                                }
                            }
                            div class="kv-row" {
                                div class="kv-label" { (help_q("Additional calldata sent to the target address")) "Input Data:" }
                                div class="kv-val" {
                                    div style="margin-bottom:6px;display:flex;gap:6px;align-items:center;" {
                                        span class="xsmall muted" { "View Input As:" }
                                        select onchange="switchInputMode(this.value)" style="padding:3px 8px;border:1px solid var(--border-strong);border-radius:6px;background:var(--bg-card);color:var(--text-primary);font-size:0.78rem;" {
                                            option value="default" { "Default View" }
                                            option value="utf8" { "UTF-8" }
                                            option value="original" { "Original (Hex)" }
                                        }
                                    }
                                    div id="input-view-default" class="code-box" {
                                        @if tx.input.is_empty() {
                                            "0x"
                                        } @else if let Some(sel) = selector_opt {
                                            "Function: " (tx.method_name) "\n"
                                            "MethodID: " (sel) "\n"
                                            @for (idx, word) in words.iter().enumerate() {
                                                "[" (idx) "]: " (word) "\n"
                                            }
                                        } @else {
                                            (raw_hex)
                                        }
                                    }
                                    div id="input-view-utf8" class="code-box" style="display:none;" { (utf8_view) }
                                    div id="input-view-original" class="code-box" style="display:none;" { (raw_hex) }
                                    @if let Some(dec) = decoded_input {
                                        div style="margin-top:10px;" {
                                            div class="xsmall muted" style="margin-bottom:4px;font-weight:600;" {
                                                "Decoded Input Data: " code { (dec.signature) }
                                            }
                                            div class="table-wrap" style="border:1px solid var(--border-color);border-radius:8px;overflow:hidden;" {
                                                table class="data-table" {
                                                    thead {
                                                        tr {
                                                            th { "#" }
                                                            th { "Name" }
                                                            th { "Type" }
                                                            th { "Data" }
                                                        }
                                                    }
                                                    tbody {
                                                        @for p in &dec.params {
                                                            tr {
                                                                td { (p.index) }
                                                                td class="mono" { (p.name) }
                                                                td class="mono muted" { (p.ty) }
                                                                td class="mono" style="white-space:normal;word-break:break-all;" {
                                                                    @if p.ty == "address" && let Ok(a) = p.value.parse::<Address>() {
                                                                        (render_address_link(&a, true))
                                                                    } @else {
                                                                        (p.value)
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
                            }
                        }
                    }
                }
            }
        }
    };

    page_shell(
        &format!("Transaction {}", tx.hash.short()),
        stats,
        "txs",
        true,
        body,
    )
}

/// Symbol and exact amount of a transfer.
fn transfer_amount(transfer: &TokenTransfer, units: &TokenUnits) -> (String, String) {
    let known = units.get(&(transfer.token_address, transfer.block_number));
    let decimals = match transfer.standard {
        TokenStandard::Erc20 => known.map(|unit| unit.decimals),
        // Whole pieces.
        TokenStandard::Erc721 | TokenStandard::Erc1155 => Some(0),
    };
    let symbol = known.map_or_else(|| transfer.token_address.short(), TokenUnit::label);
    (symbol, format_token_units(&transfer.amount_hex, decimals))
}

fn render_inline_transfer(tt: &TokenTransfer, units: &TokenUnits) -> Markup {
    let (symbol, amount) = transfer_amount(tt, units);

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

#[allow(clippy::too_many_arguments)]
pub fn address_page(
    stats: &ChainStats,
    address: Address,
    ens_name: Option<&str>,
    eip7702_delegate: Option<Address>,
    balance_wei: Option<u128>,
    nonce: Option<u64>,
    is_contract: bool,
    bytecode_len: usize,
    contract: Option<&ContractInfo>,
    proxy_impl_contract: Option<&ContractInfo>,
    txs: &PageResult<Transaction>,
    internal_txs: &PageResult<InternalTx>,
    transfers: &PageResult<TokenTransfer>,
    units: &TokenUnits,
    active_tab: &str,
) -> HtmlPage {
    let checksum = address.to_checksum();
    let label = lookup_label_record(&address);
    let is_code_section = matches!(
        active_tab,
        "code" | "read" | "write" | "readProxy" | "writeProxy"
    );

    // Distinct tokens interacted with by this address for the Token Holdings dropdown
    let mut seen_tokens: Vec<(Address, String)> = Vec::new();
    for tt in &transfers.items {
        if !seen_tokens.iter().any(|(a, _)| *a == tt.token_address) {
            let name = lookup_known_token(&tt.token_address)
                .map(|i| format!("{} ({})", i.name, i.symbol))
                .unwrap_or_else(|| tt.token_address.short());
            seen_tokens.push((tt.token_address, name));
        }
    }

    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" {
                        (address_avatar(&address))
                        (if is_contract { "Contract" } else { "Address" })
                        " "
                        span class="mono" style="font-size:0.95rem;font-weight:400;" { (checksum) }
                        (render_copy_btn(&checksum))
                    }
                    div style="margin-top:6px;display:flex;gap:6px;align-items:center;flex-wrap:wrap;" {
                        @if let Some(ens) = ens_name {
                            span class="pill pill-success" { "ENS: " (ens) }
                        }
                        @if let Some(lbl) = &label {
                            span class=(if lbl.is_warning { "pill pill-fail" } else { "label-tag" }) {
                                (lbl.name_tag)
                            }
                            span class="pill xsmall" { (lbl.category) }
                        }
                        @if let Some(c) = contract && let Some(pt) = &c.proxy_type {
                            span class="pill pill-violet xsmall" { (pt) }
                        }
                        @if let Some(del) = eip7702_delegate {
                            span class="pill pill-violet xsmall" { "EIP-7702 Delegated EOA" }
                            span class="small muted" { "→ " (render_address_link(&del, false)) }
                        }
                    }
                }
                div style="display:flex;gap:8px;flex-wrap:wrap;" {
                    a href=(format!("/tokenapprovalchecker?a={checksum}")) class="icon-btn" {
                        "Approvals"
                    }
                    a href=(format!("/export/address/{checksum}.csv")) class="icon-btn" {
                        "Download CSV Export"
                    }
                }
            }

            @if let Some(del) = eip7702_delegate {
                div class="action-banner" style="margin-bottom:14px;" {
                    "EIP-7702 Delegated EOA: This account delegates execution (0xef0100) to smart contract "
                    (render_address_link(&del, true))
                }
            }

            @if let Some(lbl) = &label && lbl.is_warning {
                div class="warning-banner" {
                    "Security Alert: This address is flagged as \"" (lbl.name_tag) "\" (" (lbl.category) "). Exercise extreme caution."
                }
            }

            // 3-Column Summary Cards
            div class="summary-grid-3" {
                div class="card card-body" {
                    div style="font-weight:700;margin-bottom:10px;" { "Overview" }
                    div class="stat-label" { "ETH Balance" }
                    div class="stat-value" style="margin-bottom:10px;display:flex;align-items:center;gap:5px;" {
                        (icon_eth())
                        @match balance_wei {
                            Some(wei) => { (format_eth(wei)) " ETH" }
                            None => span class="muted small" { "Not available from the node" }
                        }
                    }
                    @if let (Some(wei), Some(price)) = (balance_wei, stats.eth_price_usd) {
                        div class="stat-label" { "ETH Value" }
                        div class="stat-value" style="margin-bottom:10px;" {
                            (format_usd(wei, Some(price)).unwrap_or_default())
                            " "
                            span class="xsmall muted" { "(@" (format_price_usd(price)) "/ETH)" }
                        }
                    }
                    div class="stat-label" { "Token Holdings" }
                    select class="token-dropdown" onchange="if(this.value)window.location=this.value;" {
                        option value="" {
                            (seen_tokens.len()) " Tokens Detected (Select to filter)"
                        }
                        @for (taddr, tname) in &seen_tokens {
                            option value=(format!("/token/{}?a={checksum}", taddr.to_checksum())) {
                                (tname)
                            }
                        }
                    }
                }

                div class="card card-body" {
                    div style="font-weight:700;margin-bottom:10px;" { "More Info" }
                    div class="stat-label" { "Public Name Tag / ENS" }
                    div style="margin-bottom:10px;display:flex;gap:6px;flex-wrap:wrap;" {
                        @if let Some(ens) = ens_name {
                            span class="pill pill-success" { (ens) }
                        }
                        @if let Some(lbl) = &label {
                            span class="label-tag" { (lbl.name_tag) }
                        } @else if ens_name.is_none() {
                            span class="muted small" { "Not labeled yet" }
                        }
                    }
                    div class="stat-label" { "Account Nonce / Type" }
                    div class="small" {
                        "Nonce: " strong { (nonce.map_or("not available".to_string(), |n| n.to_string())) } " • "
                        @if is_contract {
                            "Smart Contract (" (format_u64_commas(bytecode_len as u64)) " bytes)"
                        } @else {
                            "Externally Owned Account (EOA)"
                        }
                    }
                }

                div class="card card-body" {
                    div style="font-weight:700;margin-bottom:10px;" { "Tracker & Proxy Info" }
                    div class="stat-label" { "Indexed Activity" }
                    div class="small" style="margin-bottom:10px;" {
                        strong { (txs.total_text()) } " Transactions • "
                        strong { (transfers.total_text()) } " Token Transfers"
                    }
                    @if let Some(c) = contract && let Some(impl_addr) = &c.proxy_implementation {
                        div class="stat-label" { "Proxy Implementation" }
                        div class="small" style="margin-bottom:8px;" {
                            (render_address_link(impl_addr, true))
                        }
                    } @else {
                        div class="stat-label" { "Token Tracker" }
                        div class="small" {
                            @if let Some(tok) = lookup_known_token(&address) {
                                a href=(format!("/token/{checksum}")) { (tok.name) " (" (tok.symbol) ")" }
                            } @else {
                                a href=(format!("/token/{checksum}")) { "Open Token Tracker View" }
                            }
                        }
                    }
                }
            }

            div class="tabs" {
                a href=(format!("/address/{checksum}"))
                  class=(if active_tab == "txs" { "tab active" } else { "tab" }) {
                    "Transactions (" (txs.total_text()) ")"
                }
                a href=(format!("/address/{checksum}?tab=internaltx"))
                  class=(if active_tab == "internaltx" { "tab active" } else { "tab" }) {
                    "Internal Transactions (" (internal_txs.total_text()) ")"
                }
                a href=(format!("/address/{checksum}?tab=tokentxns"))
                  class=(if active_tab == "tokentxns" { "tab active" } else { "tab" }) {
                    "Token Transfers (ERC-20) (" (transfers.total_text()) ")"
                }
                @if is_contract || eip7702_delegate.is_some() {
                    a href=(format!("/address/{checksum}?tab={}", if eip7702_delegate.is_some() && proxy_impl_contract.is_some() { "readProxy" } else { "code" }))
                      class=(if is_code_section { "tab active" } else { "tab" }) {
                        (if eip7702_delegate.is_some() { "Delegated Code" } else { "Contract" })
                        @if contract.map(|c| c.verified).unwrap_or(false) || proxy_impl_contract.is_some() {
                            " ✓"
                        }
                    }
                }
            }

            @if active_tab == "internaltx" {
                div class="card" {
                    div class="card-header" {
                        span class="small muted" { "Latest " (internal_txs.items.len()) " internal transactions" }
                        (render_pager(&format!("/address/{checksum}?tab=internaltx"), internal_txs))
                    }
                    (internal_txs_table(&internal_txs.items))
                }
            } @else if active_tab == "tokentxns" {
                div class="card" {
                    div class="card-header" {
                        span class="small muted" { "Latest " (transfers.items.len()) " token transfers" }
                        (render_pager(&format!("/address/{checksum}?tab=tokentxns"), transfers))
                    }
                    (token_transfers_table(&transfers.items, units, Some(address)))
                }
            } @else if is_code_section {
                (render_contract_section(&checksum, bytecode_len, contract, proxy_impl_contract, active_tab))
            } @else {
                div class="card" {
                    div class="card-header" {
                        span class="small muted" {
                            "Latest " (txs.items.len()) " indexed transactions, in total " (txs.total_text())
                        }
                        (render_pager(&format!("/address/{checksum}"), txs))
                    }
                    (tx_table(&txs.items, Some(address)))
                }
            }
        }
    };

    page_shell(
        &format!("Address {}", address.short()),
        stats,
        "txs",
        true,
        body,
    )
}

fn render_contract_section(
    target_checksum: &str,
    bytecode_len: usize,
    contract: Option<&ContractInfo>,
    proxy_impl: Option<&ContractInfo>,
    active_tab: &str,
) -> Markup {
    let has_proxy = proxy_impl.is_some();
    html! {
        div class="card card-body" {
            // Contract Sub-Tabs: Code | Read Contract | Write Contract | Read as Proxy | Write as Proxy
            div class="tabs" style="margin-bottom:16px;" {
                a href=(format!("/address/{target_checksum}?tab=code"))
                  class=(if active_tab == "code" { "tab active" } else { "tab" }) { "Code" }
                @if contract.is_some() {
                    a href=(format!("/address/{target_checksum}?tab=read"))
                      class=(if active_tab == "read" { "tab active" } else { "tab" }) { "Read Contract" }
                    a href=(format!("/address/{target_checksum}?tab=write"))
                      class=(if active_tab == "write" { "tab active" } else { "tab" }) { "Write Contract" }
                }
                @if has_proxy {
                    a href=(format!("/address/{target_checksum}?tab=readProxy"))
                      class=(if active_tab == "readProxy" { "tab active" } else { "tab" }) { "Read as Proxy" }
                    a href=(format!("/address/{target_checksum}?tab=writeProxy"))
                      class=(if active_tab == "writeProxy" { "tab active" } else { "tab" }) { "Write as Proxy" }
                }
            }

            @if active_tab == "read" && let Some(c) = contract {
                (render_abi_interaction(target_checksum, &c.address.to_checksum(), &c.abi_json, false))
            } @else if active_tab == "write" && let Some(c) = contract {
                (render_abi_interaction(target_checksum, &c.address.to_checksum(), &c.abi_json, true))
            } @else if active_tab == "readProxy" && let Some(p) = proxy_impl {
                div class="action-banner" style="margin-bottom:14px;" {
                    "Reading via Proxy Implementation: " (render_address_link(&p.address, true))
                    " (" (p.name) ")"
                }
                (render_abi_interaction(target_checksum, &p.address.to_checksum(), &p.abi_json, false))
            } @else if active_tab == "writeProxy" && let Some(p) = proxy_impl {
                div class="action-banner" style="margin-bottom:14px;" {
                    "Writing via Proxy Implementation: " (render_address_link(&p.address, true))
                    " (" (p.name) ")"
                }
                (render_abi_interaction(target_checksum, &p.address.to_checksum(), &p.abi_json, true))
            } @else if let Some(c) = contract {
                div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:10px;margin-bottom:14px;" {
                    div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;" {
                        span class="pill pill-success" { "✓ Contract Source Code Verified (" (c.match_type) ")" }
                        strong { (c.name) }
                    }
                    div class="small muted mono" style="display:flex;align-items:center;gap:10px;flex-wrap:wrap;" {
                        span {
                            "Compiler: " (c.compiler_version)
                            " • Optimizer: " (if c.optimizer_enabled { format!("Yes ({} runs)", c.optimizer_runs) } else { "No".to_string() })
                        }
                        a href=(format!("/opcode-tool?a={target_checksum}")) class="icon-btn" { "Disassemble Opcodes →" }
                    }
                }
                @if c.match_type == "similar_match" {
                    div class="action-banner" style="margin-bottom:14px;" {
                        "Similar Match: Runtime bytecode matches a verified contract with identical normalized code hash."
                    }
                }
                @if let Some(impl_addr) = &c.proxy_implementation {
                    div class="action-banner" style="margin-bottom:14px;" {
                        "Detected " (c.proxy_type.as_deref().unwrap_or("Proxy")) " → Implementation: "
                        (render_address_link(impl_addr, true))
                    }
                }
                @if !c.source_files.is_empty() {
                    @for (idx, sf) in c.source_files.iter().enumerate() {
                        div style="margin-bottom:14px;" {
                            div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:4px;" {
                                span class="small mono" style="font-weight:600;" {
                                    "File " (idx + 1) " of " (c.source_files.len()) ": " (sf.path)
                                }
                            }
                            div class="code-box code-box-syn" style="max-height:420px;" { (highlight_solidity(&sf.content)) }
                        }
                    }
                } @else {
                    div class="code-box code-box-syn" style="max-height:480px;" { (highlight_solidity(&c.source_code)) }
                }
                div style="margin-top:18px;" {
                    div class="stat-label" style="margin-bottom:6px;" { "Contract ABI (JSON)" }
                    div class="code-box" style="max-height:220px;" { (c.abi_json) }
                }
            } @else {
                p { "Contract bytecode (" (format_u64_commas(bytecode_len as u64)) " bytes) is deployed on-chain, but source code was not found in Sourcify v2 or local registry yet." }
                div style="display:flex;gap:10px;flex-wrap:wrap;" {
                    a href=(format!("/verifyContract?a={target_checksum}")) class="icon-btn" {
                        "Verify and Publish Source Code →"
                    }
                    a href=(format!("/opcode-tool?a={target_checksum}")) class="icon-btn" {
                        "Disassemble Bytecode Opcodes →"
                    }
                }
            }
        }
    }
}

fn render_abi_interaction(
    target_addr: &str,
    abi_addr: &str,
    abi_json: &str,
    is_write: bool,
) -> Markup {
    let all_fns = parse_abi_functions(abi_json);
    let fns: Vec<AbiFunction> = all_fns
        .into_iter()
        .filter(|f| {
            let is_read = f.state_mutability == "view" || f.state_mutability == "pure";
            if is_write { !is_read } else { is_read }
        })
        .collect();

    html! {
        @if is_write {
            div style="display:flex;align-items:center;gap:10px;margin-bottom:14px;flex-wrap:wrap;" {
                button type="button" class="fn-btn" style="margin-top:0;" onclick="connectWallet()" {
                    "Connect Web3 Wallet (Rabby / MetaMask)"
                }
                span id="wallet-status" class="pill" { "Not connected" }
            }
        }
        @if fns.is_empty() {
            p class="muted small" { "No " (if is_write { "write" } else { "read" }) " functions found in ABI." }
        }
        @for (idx, f) in fns.iter().enumerate() {
            details class="fn-card" open[f.inputs.is_empty() && !is_write && idx < 4] {
                summary {
                    span { (idx + 1) ". " (f.name) }
                    span class="xsmall muted" { (f.state_mutability) }
                }
                div class="fn-card-body" {
                    form data-target=(target_addr) data-abi=(abi_addr) data-sig=(f.signature)
                         onsubmit=(if is_write { "event.preventDefault(); writeContractFn(this)" } else { "event.preventDefault(); queryContractFn(this)" }) {
                        @if is_write && f.state_mutability == "payable" {
                            div style="margin-bottom:8px;" {
                                label class="xsmall muted" { "payableAmount (ETH)" }
                                input type="text" class="fn-input" data-payable="1" placeholder="0.0";
                            }
                        }
                        @for inp in &f.inputs {
                            div style="margin-bottom:8px;" {
                                label class="xsmall muted" { (inp.name) " (" (inp.ty) ")" }
                                input type="text" class="fn-input" data-arg="1" placeholder=(format!("{} ({})", inp.name, inp.ty));
                            }
                        }
                        button type="submit" class="fn-btn" {
                            (if is_write { "Write" } else { "Query" })
                        }
                        div class="fn-result" {}
                    }
                }
            }
        }
    }
}

pub fn internal_txs_table(items: &[InternalTx]) -> Markup {
    html! {
        div class="table-wrap" {
            table class="data-table" {
                thead {
                    tr {
                        th { "Parent Txn Hash" }
                        th { "Block" }
                        th { "Type" }
                        th { "From" }
                        th {}
                        th { "To" }
                        th { "Value" }
                        th { "Gas Used" }
                    }
                }
                tbody {
                    @if items.is_empty() {
                        tr {
                            td colspan="8" class="muted" style="text-align:center;padding:24px;" {
                                "No internal transactions indexed yet (enable debug_traceTransaction on your local ethrex node to index internal calls)."
                            }
                        }
                    }
                    @for it in items {
                        tr {
                            td class="mono" {
                                a href=(format!("/tx/{}", it.tx_hash)) { (it.tx_hash.short()) }
                            }
                            td { a href=(format!("/block/{}", it.block_number)) { (it.block_number) } }
                            td { span class="pill" { (it.call_type) } }
                            td { (render_address_link(&it.from, false)) }
                            td { span class="pill pill-success" { "→" } }
                            td {
                                @if let Some(to) = &it.to {
                                    (render_address_link(to, false))
                                } @else {
                                    span class="pill" { "CREATE" }
                                }
                            }
                            td { (format_eth_short(it.value_wei)) " ETH" }
                            td class="muted small" { (format_u64_commas(it.gas_used)) }
                        }
                    }
                }
            }
        }
    }
}

pub fn internal_txs_page(stats: &ChainStats, page: &PageResult<InternalTx>) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Contract Internal Transactions" }
                (render_pager("/txsInternal", page))
            }
            div class="card" {
                (internal_txs_table(&page.items))
            }
        }
    };
    page_shell("Contract Internal Transactions", stats, "txs", true, body)
}

pub fn token_transfers_table(
    transfers: &[TokenTransfer],
    units: &TokenUnits,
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
                            span class="col-toggle age-header-label" onclick="toggleAgeUtc()" { "Age" }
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
                        @let (symbol, amount) = transfer_amount(t, units);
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
                            td { (amount) }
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

#[allow(clippy::too_many_arguments)]
pub fn token_page(
    stats: &ChainStats,
    token_addr: Address,
    info: Option<&TokenInfo>,
    holder_filter: Option<Address>,
    holder_balance_hex: Option<&str>,
    transfers: &PageResult<TokenTransfer>,
    units: &TokenUnits,
    holders: Result<&[TokenHolder], &String>,
    active_tab: &str,
) -> HtmlPage {
    let holders_error = holders.map(|_| ());
    let holders = holders.unwrap_or_default();
    let checksum = token_addr.to_checksum();
    let name = info.map(|i| i.name.as_str()).unwrap_or("ERC-20 Token");
    let symbol = info.map(|i| i.symbol.as_str()).unwrap_or("TOKEN");
    let decimals = info.and_then(|i| i.decimals);
    let supply_fmt = info
        .and_then(|i| i.total_supply_hex.as_deref())
        .map(|h| format_token_units(h, decimals));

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
                a href=(format!("/address/{checksum}?tab=code")) class="icon-btn" { "View Contract & Read/Write →" }
            }

            div class="summary-grid-3" {
                div class="card card-body" {
                    div style="font-weight:700;margin-bottom:10px;" { "Overview" }
                    div class="stat-label" { "Max Total Supply" }
                    div class="stat-value" style="margin-bottom:10px;" {
                        @if let Some(sup) = &supply_fmt {
                            (sup) " " (symbol)
                        } @else {
                            (symbol)
                        }
                    }
                    div class="stat-label" { "Indexed Transfers / Active Holders" }
                    div class="stat-value" {
                        (transfers.total_text()) " • " (if holders_error.is_ok() { holders.len().to_string() } else { "—".to_string() }) " ranked"
                    }
                }
                div class="card card-body" {
                    div style="font-weight:700;margin-bottom:10px;" { "Contract Info" }
                    div class="stat-label" { "Token Contract" }
                    div class="mono small" style="margin-bottom:10px;" {
                        (render_address_link(&token_addr, true))
                    }
                    div class="stat-label" { "Decimals" }
                    div class="stat-value" { (decimals.map_or("Not reported by the contract".to_string(), |d| d.to_string())) }
                }
                div class="card card-body" {
                    div style="font-weight:700;margin-bottom:10px;" { "Filter by Holder" }
                    form action=(format!("/token/{checksum}")) method="get" style="display:flex;gap:6px;" {
                        input type="text" name="a" placeholder="0x holder address..."
                            value=(holder_filter.map(|h| h.to_checksum()).unwrap_or_default())
                            style="flex:1;padding:6px 8px;border:1px solid var(--border-strong);border-radius:6px;background:var(--bg-subtle);color:var(--text-primary);";
                        button type="submit" class="icon-btn" { "Filter" }
                    }
                }
            }

            @if let Some(holder) = holder_filter {
                div class="card card-body" style="margin-bottom:16px;border-left:4px solid var(--accent);" {
                    div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px;" {
                        div {
                            strong { "Filtered by Token Holder: " }
                            (render_address_link(&holder, true))
                            " • "
                            a href=(format!("/token/{checksum}")) { "Clear Filter" }
                        }
                        @if let Some(bal_hex) = holder_balance_hex {
                            div class="stat-value" {
                                "Live Balance: " (format_token_units(bal_hex, decimals)) " " (symbol)
                            }
                        }
                    }
                }
            }

            div class="tabs" {
                a href=(base_url)
                  class=(if active_tab == "transfers" { "tab active" } else { "tab" }) { "Transfers" }
                a href=(format!("/token/{checksum}?tab=holders"))
                  class=(if active_tab == "holders" { "tab active" } else { "tab" }) {
                    "Holders" @if holders_error.is_ok() { " (" (holders.len()) ")" }
                }
                a href=(format!("/address/{checksum}?tab=code")) class="tab" { "Contract" }
            }

            @if active_tab == "holders" {
                div class="card" {
                    div class="card-header" {
                        span { "Top Indexed Token Holders" }
                    }
                    div class="table-wrap" {
                        table class="data-table" {
                            thead {
                                tr {
                                    th { "Rank" }
                                    th { "Address" }
                                    th { "Quantity" }
                                    th { "Percentage" }
                                }
                            }
                            tbody {
                                @if let Err(reason) = holders_error {
                                    tr {
                                        td colspan="4" class="muted" style="text-align:center;padding:24px;" { (reason) }
                                    }
                                } @else if holders.is_empty() {
                                    tr {
                                        td colspan="4" class="muted" style="text-align:center;padding:24px;" {
                                            "No holder balances tracked yet for this token."
                                        }
                                    }
                                }
                                @for (rank, h) in holders.iter().enumerate() {
                                    tr {
                                        td { (rank + 1) }
                                        td { (render_address_link(&h.address, true)) }
                                        td class="mono" {
                                            (format_token_units(&format!("0x{:x}", h.balance_raw), decimals)) " " (symbol)
                                        }
                                        td {
                                            (format!("{:.2}%", h.share_pct))
                                            span class="progress progress-mid" {
                                                span style=(format!("width:{:.0}%", h.share_pct.min(100.0))) {}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } @else {
                div class="card" {
                    div class="card-header" {
                        span { "Transfers" }
                        (render_pager(&base_url, transfers))
                    }
                    (token_transfers_table(&transfers.items, units, holder_filter))
                }
            }
        }
    };

    page_shell(
        &format!("{name} ({symbol}) Token Tracker"),
        stats,
        "tokens",
        true,
        body,
    )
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
                                    td { (t.decimals.map_or("—".to_string(), |d| d.to_string())) }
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

pub fn tokentxns_page(
    stats: &ChainStats,
    page: &PageResult<TokenTransfer>,
    units: &TokenUnits,
) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Token Transfers" }
                (render_pager("/tokentxns", page))
            }
            div class="card" {
                (token_transfers_table(&page.items, units, None))
            }
        }
    };
    page_shell("Token Transfers", stats, "tokentxns", true, body)
}

pub fn beacon_page(stats: &ChainStats, head: Option<&ConsensusBlockInfo>) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Beacon Chain Consensus (ethlambda)" }
                @if let Some(beacon) = &stats.beacon {
                    span class="pill pill-success" { "Connected • " (beacon.client_version) }
                } @else {
                    span class="pill" { "Waiting for ethlambda on :5052" }
                }
            }
            @if let Some(beacon) = &stats.beacon {
            div class="summary-grid-3" {
                div class="card card-body" {
                    div class="stat-label" { "Current Slot / Epoch" }
                    div class="stat-value" {
                        "Slot " (format_u64_commas(beacon.head_slot))
                        " (Epoch " (format_u64_commas(beacon.head_epoch)) ")"
                    }
                }
                div class="card card-body" {
                    div class="stat-label" { "Finalized / Justified Epoch" }
                    div class="stat-value" {
                        "Finalized: " (format_u64_commas(beacon.finalized_epoch))
                        " • Justified: " (format_u64_commas(beacon.justified_epoch))
                    }
                }
                div class="card card-body" {
                    div class="stat-label" { "Sync Distance" }
                    div class="stat-value" { (format_u64_commas(beacon.sync_distance)) " slots" }
                }
            }
            } @else {
                div class="card card-body muted" { "No Beacon API is connected. Set " code { "--ethlambda-beacon" } " to see consensus data." }
            }
            div class="card" {
                div class="card-header" { span { "LambdaClass Full-Stack Node Status" } }
                div class="kv-list" {
                    div class="kv-row" {
                        div class="kv-label" { "Execution Layer (EL):" }
                        div class="kv-val" { strong { (stats.ethrex_client_version) } " (Head #" (format_u64_commas(stats.head_block)) ")" }
                    }
                    div class="kv-row" {
                        div class="kv-label" { "Consensus Layer (CL):" }
                        div class="kv-val" { strong { (stats.beacon.as_ref().map_or("Not connected", |b| b.client_version.as_str())) } }
                    }
                    @if let Some(h) = head {
                        div class="kv-sep" {}
                        div class="kv-row" {
                            div class="kv-label" { "Head Proposer Index:" }
                            div class="kv-val" { (h.proposer_index) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { "Head Block Root:" }
                            div class="kv-val mono" { (h.block_root) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { "Parent Root:" }
                            div class="kv-val mono" { (h.parent_root) }
                        }
                        div class="kv-row" {
                            div class="kv-label" { "Beacon State Root:" }
                            div class="kv-val mono" { (h.state_root) }
                        }
                    }
                }
            }
        }
    };
    page_shell("Beacon Consensus (ethlambda)", stats, "beacon", true, body)
}

pub fn unit_converter_page(stats: &ChainStats) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" { "Ethereum Unit Converter" }
            }
            div class="card card-body" style="max-width:640px;" {
                p class="muted small" { "Instant Wei / Gwei / Ether converter." }
                div style="margin-bottom:12px;" {
                    div class="stat-label" { "Wei (10^-18 ETH)" }
                    input id="u-wei" type="text" value="1000000000000000000" oninput="convUnit('wei')"
                        style="width:100%;padding:8px 10px;border:1px solid var(--border-strong);border-radius:8px;background:var(--bg-subtle);color:var(--text-primary);font-family:var(--font-mono);";
                }
                div style="margin-bottom:12px;" {
                    div class="stat-label" { "Gwei (10^-9 ETH)" }
                    input id="u-gwei" type="text" value="1000000000" oninput="convUnit('gwei')"
                        style="width:100%;padding:8px 10px;border:1px solid var(--border-strong);border-radius:8px;background:var(--bg-subtle);color:var(--text-primary);font-family:var(--font-mono);";
                }
                div {
                    div class="stat-label" { "Ether (1 ETH)" }
                    input id="u-eth" type="text" value="1" oninput="convUnit('eth')"
                        style="width:100%;padding:8px 10px;border:1px solid var(--border-strong);border-radius:8px;background:var(--bg-subtle);color:var(--text-primary);font-family:var(--font-mono);";
                }
                script {
                    (PreEscaped(r#"
                    function convUnit(src){
                      var v = parseFloat(document.getElementById('u-'+src).value);
                      if(isNaN(v)) return;
                      var wei = src==='wei' ? v : src==='gwei' ? v*1e9 : v*1e18;
                      if(src!=='wei') document.getElementById('u-wei').value = Math.round(wei);
                      if(src!=='gwei') document.getElementById('u-gwei').value = wei/1e9;
                      if(src!=='eth') document.getElementById('u-eth').value = wei/1e18;
                    }
                    "#))
                }
            }
        }
    };
    page_shell("Unit Converter", stats, "tools", true, body)
}

/// The cost of `gas` at `price`: in dollars when an ETH price is known, else in ETH.
fn gas_cost(price: u128, gas: u128, stats: &ChainStats) -> String {
    let wei = price.saturating_mul(gas);
    format_usd(wei, stats.eth_price_usd).unwrap_or_else(|| format!("{} ETH", format_eth(wei)))
}

pub fn gas_tracker_page(stats: &ChainStats) -> HtmlPage {
    let base = stats.base_fee_wei;
    let prio = stats.priority_fee_wei;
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
                        "ETH Transfer (~21k gas): " (gas_cost(low, 21_000, stats))
                    }
                }
                div class="card card-body" style="text-align:center;" {
                    div class="stat-label" { "Average" }
                    div style="font-size:1.6rem;font-weight:700;color:var(--text-primary);margin:6px 0;" {
                        (format_gwei(avg)) " Gwei"
                    }
                    div class="small muted" {
                        "ERC-20 Transfer (~65k gas): " (gas_cost(avg, 65_000, stats))
                    }
                }
                div class="card card-body" style="text-align:center;" {
                    div class="stat-label" { "High" }
                    div style="font-size:1.6rem;font-weight:700;color:#dc3545;margin:6px 0;" {
                        (format_gwei(high)) " Gwei"
                    }
                    div class="small muted" {
                        "DEX Swap (~150k gas): " (gas_cost(high, 150_000, stats))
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
                div {
                    h1 class="page-title" { "Verify & Publish Contract Source Code" }
                    p class="muted small" {
                        "Compiles Solidity locally via sandboxed " code { "solc --standard-json" }
                        ", strips CBOR metadata, masks immutables, and verifies bytecode directly against ethrex."
                    }
                }
            }
            div class="feed-grid" {
                div class="card card-body" {
                    form onsubmit="event.preventDefault(); submitVerifyContract(this)" {
                        div style="margin-bottom:12px;" {
                            div class="stat-label" { "Contract Address" }
                            input name="contractaddress" type="text" class="fn-input" required
                                value=(prefill_addr.unwrap_or("")) placeholder="0x...";
                        }
                        div style="display:grid;grid-template-columns:1fr 1fr;gap:10px;margin-bottom:12px;" {
                            div {
                                div class="stat-label" { "Contract Name" }
                                input name="contractname" type="text" class="fn-input" required
                                    placeholder="MyToken or src/MyToken.sol:MyToken";
                            }
                            div {
                                div class="stat-label" { "Compiler Format" }
                                select name="codeformat" class="fn-input" {
                                    option value="solidity-single-file" { "Solidity (Single File)" }
                                    option value="solidity-standard-json-input" { "Solidity (Standard JSON Input)" }
                                }
                            }
                        }
                        div style="display:grid;grid-template-columns:1fr 1fr 1fr;gap:10px;margin-bottom:12px;" {
                            div {
                                div class="stat-label" { "Optimizer" }
                                select name="optimizationUsed" class="fn-input" {
                                    option value="0" { "Disabled" }
                                    option value="1" { "Enabled" }
                                }
                            }
                            div {
                                div class="stat-label" { "Optimizer Runs" }
                                input name="runs" type="number" class="fn-input" value="200";
                            }
                            div {
                                div class="stat-label" { "EVM Version" }
                                input name="evmversion" type="text" class="fn-input" placeholder="default (paris / shanghai / cancun)";
                            }
                        }
                        div style="margin-bottom:12px;" {
                            div class="stat-label" { "Solidity Source Code (or Standard JSON Input)" }
                            textarea name="sourceCode" rows="12" class="fn-input" required
                                placeholder="// SPDX-License-Identifier: MIT\npragma solidity ^0.8.28;\ncontract Counter { ... }"
                                style="resize:vertical;font-family:var(--font-mono);font-size:0.78rem;" {}
                        }
                        button type="submit" class="fn-btn" { "Compile & Verify Bytecode →" }
                    }
                    div id="verify-output" style="margin-top:14px;" {}
                }

                div class="card card-body" {
                    div style="font-weight:700;margin-bottom:10px;" { "Foundry CLI Verification (Etherscan V2 Drop-In)" }
                    p class="muted small" {
                        "Use standard " code { "forge verify-contract" } " pointed directly at your ethrex-scan instance:"
                    }
                    div class="code-box" style="margin-bottom:14px;" {
                        "forge verify-contract \\\n  --verifier custom \\\n  --verifier-url http://localhost:3000/v2/api \\\n  " (prefill_addr.unwrap_or("0xYourContractAddress")) " src/Contract.sol:MyContract"
                    }
                    div style="font-weight:700;margin-bottom:8px;" { "What gets checked automatically" }
                    ul class="small muted" style="padding-left:18px;display:flex;flex-direction:column;gap:6px;" {
                        li { strong { "Exact & Partial Bytecode Match:" } " Strips CBOR IPFS/Solc metadata and masks Solidity immutable references." }
                        li { strong { "Similar Contracts:" } " Stores normalized Keccak-256 code_hash so identical factory clones auto-verify instantly." }
                        li { strong { "Proxy Detection:" } " EIP-1167, EIP-1967, Beacon, OpenZeppelin Legacy, Safe masterCopy, and EIP-2535 Diamond facets." }
                    }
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

pub fn simulate_page(stats: &ChainStats, prefill_tx: Option<&Transaction>) -> HtmlPage {
    // The example call is a contract of Mainnet.
    let example = |text: &str| match stats.chain_id {
        1 => text.to_string(),
        _ => String::new(),
    };
    let from = prefill_tx
        .map(|t| t.from.to_checksum())
        .unwrap_or_else(|| example("0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"));
    let to = match prefill_tx {
        // Empty for a contract creation.
        Some(tx) => tx.to.map(|a| a.to_checksum()).unwrap_or_default(),
        None => example("0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"),
    };
    let value_wei = prefill_tx
        .map(|t| t.value_wei.to_string())
        .unwrap_or_else(|| "0".to_string());
    let data_hex = prefill_tx
        .map(|t| format!("0x{}", hex::encode(&t.input)))
        .unwrap_or_else(|| example("0x95d89b41")); // symbol()
    let block_tag = prefill_tx
        .map(|t| t.block_number.saturating_sub(1).to_string())
        .unwrap_or_else(|| "latest".to_string());

    let body = html! {
        div class="container" {
            div class="page-header" {
                h1 class="page-title" {
                    (icon_bolt())
                    "Transaction Simulator & Debugger"
                }
                span class="pill pill-success" { "Live ethrex eth_call + estimateGas + debug_traceCall" }
            }

            div class="feed-grid" style="margin-top:0;" {
                div class="card card-body" {
                    form id="sim-form" onsubmit="event.preventDefault(); runSimulation(this)" {
                        div style="margin-bottom:12px;" {
                            div class="stat-label" { "From (Caller Address)" }
                            input name="from" type="text" class="fn-input" value=(from);
                        }
                        div style="margin-bottom:12px;" {
                            div class="stat-label" { "To (Target Contract / Address)" }
                            input name="to" type="text" class="fn-input" value=(to) placeholder="Empty to create a contract with the calldata as init code";
                        }
                        div style="display:grid;grid-template-columns:1fr 1fr;gap:10px;margin-bottom:12px;" {
                            div {
                                div class="stat-label" { "Value (Wei)" }
                                input name="value_wei" type="text" class="fn-input" value=(value_wei);
                            }
                            div {
                                div class="stat-label" { "Block Number or Tag" }
                                input name="block_tag" type="text" class="fn-input" value=(block_tag);
                            }
                        }
                        div style="margin-bottom:12px;" {
                            div class="stat-label" { "Calldata (Hex)" }
                            textarea name="data" rows="4" class="fn-input" style="resize:vertical;" { (data_hex) }
                        }
                        button type="submit" class="fn-btn" { "Run Simulation →" }
                    }
                }

                div class="card" {
                    div class="card-header" {
                        span { "Simulation Result" }
                        span id="sim-latency" class="xsmall muted mono" { "Ready" }
                    }
                    div class="card-body" id="sim-output" {
                        p class="muted small" {
                            "Click \"Run Simulation\" to execute against ethrex and inspect return data, gas usage, revert reasons, and execution call traces."
                        }
                    }
                }
            }
        }
    };
    page_shell("Transaction Simulator", stats, "apis", true, body)
}

pub fn charts_page(stats: &ChainStats, storage_backend: &str) -> HtmlPage {
    let total_chart_txs: u64 = stats.daily_tx_history.iter().map(|d| d.tx_count).sum();
    let max_day: u64 = stats
        .daily_tx_history
        .iter()
        .map(|d| d.tx_count)
        .max()
        .unwrap_or(1)
        .max(1);

    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" { "Network Charts & Statistics" }
                    p class="muted small" {
                        "Live daily transaction history and chain telemetry backed by "
                        code { (storage_backend) }
                        "."
                    }
                }
                a href="/api/v1/charts" class="icon-btn" { "JSON API →" }
            }

            div class="summary-grid-3" {
                div class="card card-body" {
                    div class="stat-label" { "Indexed Blocks" }
                    div class="stat-value mono" { (format_u64_commas(stats.indexed_blocks)) }
                }
                div class="card card-body" {
                    div class="stat-label" { "Indexed Transactions" }
                    div class="stat-value mono" { (format_u64_commas(stats.indexed_txs)) }
                }
                div class="card card-body" {
                    div class="stat-label" { "Live Throughput / Base Fee" }
                    div class="stat-value mono" {
                        (format!("{:.1} TPS", stats.tps))
                        " · "
                        (format_gwei(stats.base_fee_wei)) " Gwei"
                    }
                }
            }

            div class="card" style="margin-top:16px;" {
                div class="card-header" {
                    span { "Daily Transaction History (" (stats.daily_tx_history.len()) " Days)" }
                    span class="xsmall muted mono" { "Total: " (format_u64_commas(total_chart_txs)) " txns" }
                }
                div class="card-body" {
                    @if stats.daily_tx_history.is_empty() {
                        p class="muted small" {
                            "No historical daily buckets yet. Run with PostgreSQL or ClickHouse (or `ethrex-scan backfill`) to populate multi-day network charts."
                        }
                    } @else {
                        div style="display:flex;flex-direction:column;gap:8px;" {
                            @for d in &stats.daily_tx_history {
                                @let pct = ((d.tx_count as f64 / max_day as f64) * 100.0).clamp(2.0, 100.0);
                                div style="display:grid;grid-template-columns:110px 1fr 110px;align-items:center;gap:12px;" {
                                    span class="mono small muted" { (d.date) }
                                    div style="height:18px;background:var(--bg-subtle);border-radius:4px;overflow:hidden;border:1px solid var(--border);" {
                                        div style=(format!("height:100%;width:{pct:.1}%;background:var(--accent);")) {}
                                    }
                                    span class="mono small" style="text-align:right;font-weight:600;" {
                                        (format_u64_commas(d.tx_count))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    page_shell("Charts & Statistics", stats, "blocks", true, body)
}

pub fn forked_blocks_page(stats: &ChainStats, forked: &[ForkedBlock]) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" { "Forked Blocks (Reorgs)" }
                    p class="muted small" {
                        "Non-canonical blocks detected during execution chain reorganizations before ethlambda finality."
                    }
                }
                a href="/api/v1/blocks/forked" class="icon-btn" { "JSON API →" }
            }

            div class="card" {
                div class="card-header" {
                    span { "Recorded Non-Canonical Blocks (" (forked.len()) ")" }
                    @if let Some(number) = stats.finalized_block {
                        span class="xsmall muted" { "Finalized Height: #" (format_u64_commas(number)) }
                    }
                }
                div class="table-wrap" {
                    table class="data-table" {
                        thead {
                            tr {
                                th { "Block" }
                                th { "Age" }
                                th { "Txns" }
                                th { "Orphaned Block Hash" }
                                th { "Parent Hash" }
                            }
                        }
                        tbody {
                            @if forked.is_empty() {
                                tr {
                                    td colspan="5" style="text-align:center;padding:28px;" class="muted" {
                                        "No reorged/forked blocks observed yet. Canonical chain is clean."
                                    }
                                }
                            } @else {
                                @for fb in forked {
                                    tr {
                                        td class="mono" { "#" (format_u64_commas(fb.block_number)) }
                                        td class="muted small" title=(format_utc(fb.timestamp)) { (format_age(fb.timestamp)) }
                                        td class="mono" { (fb.tx_count) }
                                        td class="mono small" { (fb.block_hash.short()) }
                                        td class="mono small muted" { (fb.parent_hash.short()) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    page_shell("Forked Blocks", stats, "blocks", true, body)
}

pub struct PendingTxView {
    pub hash: H256,
    pub from: Address,
    pub to: Option<Address>,
    pub value_wei: u128,
    pub gas_price_wei: u128,
    pub nonce: u64,
    pub tx_type: u8,
    pub method_name: String,
}

#[derive(Default)]
pub struct FilterFormState {
    pub address: String,
    pub from: String,
    pub to: String,
    pub method: String,
    pub tx_type: String,
    pub status: String,
    pub min_eth: String,
    pub max_eth: String,
    pub from_block: String,
    pub to_block: String,
}

pub fn blobs_page(stats: &ChainStats, blob_txs: &[Transaction]) -> HtmlPage {
    let total_blobs: usize = blob_txs.iter().map(|t| t.blob_versioned_hashes.len()).sum();
    let mut submitters: std::collections::HashMap<Address, (usize, usize)> =
        std::collections::HashMap::new();
    for tx in blob_txs {
        let entry = submitters.entry(tx.from).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += tx.blob_versioned_hashes.len();
    }
    let mut leaderboard: Vec<(Address, usize, usize)> = submitters
        .into_iter()
        .map(|(a, (txs, blobs))| (a, txs, blobs))
        .collect();
    leaderboard.sort_by_key(|(_, _, blobs)| std::cmp::Reverse(*blobs));

    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" { "EIP-4844 / PeerDAS Blob Explorer" }
                    p class="muted small" {
                        "Live Type 3 blob-carrying transactions, versioned KZG hashes, and L2 rollup batch submitter leaderboard."
                    }
                }
                a href="/api/v1/blobs" class="icon-btn" { "JSON API →" }
            }

            div class="summary-grid-3" {
                div class="card card-body" {
                    div class="stat-label" { "Live Blob Base Fee" }
                    div class="stat-value mono" {
                        (format_gwei(stats.blob_base_fee_wei)) " Gwei"
                    }
                    div class="xsmall muted mono" { (stats.blob_base_fee_wei) " Wei" }
                }
                div class="card card-body" {
                    div class="stat-label" { "Indexed Blob Txns / Blobs" }
                    div class="stat-value mono" { (blob_txs.len()) " txns · " (total_blobs) " blobs" }
                }
                div class="card card-body" {
                    div class="stat-label" { "Active Rollup Submitters" }
                    div class="stat-value mono" { (leaderboard.len()) }
                }
            }

            @if !leaderboard.is_empty() {
                div class="card" style="margin-top:16px;" {
                    div class="card-header" {
                        span { "L2 Rollup Blob Submitter Leaderboard" }
                        span class="xsmall muted" { "Ranked by blobs submitted" }
                    }
                    div class="table-wrap" {
                        table class="data-table" {
                            thead {
                                tr {
                                    th { "#" }
                                    th { "Rollup / Submitter" }
                                    th { "Blob Txns" }
                                    th { "Blobs Submitted" }
                                    th { "Share" }
                                }
                            }
                            tbody {
                                @for (idx, (addr, tx_cnt, blob_cnt)) in leaderboard.iter().take(15).enumerate() {
                                    @let share = if total_blobs > 0 { (*blob_cnt as f64 / total_blobs as f64) * 100.0 } else { 0.0 };
                                    tr {
                                        td class="mono muted" { (idx + 1) }
                                        td { (render_address_link(addr, true)) }
                                        td class="mono" { (tx_cnt) }
                                        td class="mono" style="font-weight:700;" { (blob_cnt) }
                                        td class="mono small" { (format!("{share:.1}%")) }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div class="card" style="margin-top:16px;" {
                div class="card-header" {
                    span { "Recent EIP-4844 Blob Transactions (" (blob_txs.len()) ")" }
                    span class="xsmall muted" { "Type 0x03" }
                }
                div class="table-wrap" {
                    table class="data-table" {
                        thead {
                            tr {
                                th { "Txn Hash" }
                                th { "Block" }
                                th { "Age" }
                                th { "Rollup Submitter (From)" }
                                th { "Blobs" }
                                th { "Versioned Hash (First)" }
                            }
                        }
                        tbody {
                            @if blob_txs.is_empty() {
                                tr {
                                    td colspan="6" class="muted" style="text-align:center;padding:28px;" {
                                        "No EIP-4844 blob transactions in the currently indexed window yet."
                                    }
                                }
                            }
                            @for tx in blob_txs.iter().take(50) {
                                tr {
                                    td class="mono" { a href=(format!("/tx/{}", tx.hash)) { (tx.hash.short()) } }
                                    td class="mono" { a href=(format!("/block/{}", tx.block_number)) { (tx.block_number) } }
                                    td class="muted small" title=(format_utc(tx.timestamp)) { (format_age(tx.timestamp)) }
                                    td { (render_address_link(&tx.from, false)) }
                                    td { span class="pill pill-violet" { (tx.blob_versioned_hashes.len()) " blobs" } }
                                    td class="mono small muted" {
                                        @if let Some(first) = tx.blob_versioned_hashes.first() {
                                            (first.short())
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
    page_shell("EIP-4844 Blobs", stats, "blocks", true, body)
}

pub fn pending_txs_page(stats: &ChainStats, items: &[PendingTxView]) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" { "Pending Transactions (Live Mempool)" }
                    p class="muted small" {
                        "Unconfirmed transactions currently queued in ethrex txpool / pending block."
                    }
                }
                div style="display:flex;gap:8px;" {
                    a href="/txsPending" class="icon-btn" { "Refresh" }
                    a href="/api/v1/txs/pending" class="icon-btn" { "JSON API →" }
                }
            }

            div class="card" {
                div class="card-header" {
                    span { "Mempool Queue (" (items.len()) " shown)" }
                    span class="xsmall muted" { "Live from ethrex" }
                }
                div class="table-wrap" {
                    table class="data-table" {
                        thead {
                            tr {
                                th { "Txn Hash" }
                                th { "Method" }
                                th { "Type" }
                                th { "Nonce" }
                                th { "From" }
                                th { "To" }
                                th { "Value" }
                                th { "Gas Price" }
                            }
                        }
                        tbody {
                            @if items.is_empty() {
                                tr {
                                    td colspan="8" class="muted" style="text-align:center;padding:28px;" {
                                        "No pending transactions returned by the connected RPC node (local ethrex nodes with txpool enabled display full mempool state)."
                                    }
                                }
                            }
                            @for tx in items {
                                tr {
                                    td class="mono" { a href=(format!("/tx/{}", tx.hash)) { (tx.hash.short()) } }
                                    td { span class=(method_pill_class(&tx.method_name)) { (tx.method_name) } }
                                    td class="mono small muted" { "0x" (tx.tx_type) }
                                    td class="mono small" { (tx.nonce) }
                                    td { (render_address_link(&tx.from, false)) }
                                    td {
                                        @if let Some(to) = &tx.to {
                                            (render_address_link(to, false))
                                        } @else {
                                            span class="pill" { "Contract Creation" }
                                        }
                                    }
                                    td class="mono small" { (format_eth_short(tx.value_wei)) " ETH" }
                                    td class="mono small muted" { (format_gwei(tx.gas_price_wei)) " Gwei" }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    page_shell("Pending Transactions", stats, "txs", true, body)
}

pub fn token_approval_checker_page(stats: &ChainStats, prefill: Option<&str>) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" { "Token Approvals Checker & Revoker" }
                    p class="muted small" {
                        "Inspect active ERC-20 token spending approvals verified live on-chain via ethrex, spot Unlimited risks, and revoke in 1 click."
                    }
                }
            }

            div class="card card-body" style="margin-bottom:16px;" {
                form onsubmit="event.preventDefault(); checkApprovals(this)" style="display:flex;gap:10px;flex-wrap:wrap;align-items:center;" {
                    input name="address" type="text" class="fn-input" required
                        value=(prefill.unwrap_or(""))
                        placeholder="Enter wallet address (0x...)"
                        style="flex:1;min-width:260px;margin:0;";
                    button type="submit" class="fn-btn" style="margin:0;" { "Scan Approvals →" }
                    button type="button" class="icon-btn" onclick="connectWallet()" { "Connect Wallet" }
                    span id="wallet-status" class="pill" { "Wallet disconnected" }
                }
            }

            div id="approvals-output" {
                div class="card card-body muted small" {
                    "Enter any Ethereum address above and click \"Scan Approvals\" to discover active ERC-20 allowances."
                }
            }
        }
    };
    page_shell("Token Approvals Checker", stats, "tokens", true, body)
}

pub fn advanced_filter_page(
    stats: &ChainStats,
    f: &FilterFormState,
    items: &[Transaction],
) -> HtmlPage {
    let csv_qs = format!(
        "/advanced-filter?export=csv&address={}&from={}&to={}&method={}&tx_type={}&status={}&min_eth={}&max_eth={}&from_block={}&to_block={}",
        f.address,
        f.from,
        f.to,
        f.method,
        f.tx_type,
        f.status,
        f.min_eth,
        f.max_eth,
        f.from_block,
        f.to_block
    );

    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" { "Advanced Filter" }
                    p class="muted small" {
                        "Multi-criteria transaction search across indexed history with 1-click CSV export."
                    }
                }
                a href=(csv_qs) class="icon-btn" { "Export Filtered CSV →" }
            }

            div class="card card-body" style="margin-bottom:16px;" {
                form action="/advanced-filter" method="get" {
                    div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:10px;margin-bottom:12px;" {
                        div {
                            div class="stat-label" { "Address (Any)" }
                            input name="address" type="text" class="fn-input" value=(f.address) placeholder="0x...";
                        }
                        div {
                            div class="stat-label" { "From" }
                            input name="from" type="text" class="fn-input" value=(f.from) placeholder="0x...";
                        }
                        div {
                            div class="stat-label" { "To" }
                            input name="to" type="text" class="fn-input" value=(f.to) placeholder="0x...";
                        }
                        div {
                            div class="stat-label" { "Method Name" }
                            input name="method" type="text" class="fn-input" value=(f.method) placeholder="Transfer / Swap / Approve";
                        }
                        div {
                            div class="stat-label" { "Tx Type" }
                            select name="tx_type" class="fn-input" {
                                option value="" selected[f.tx_type.is_empty()] { "All Types" }
                                option value="0" selected[f.tx_type == "0"] { "0 — Legacy" }
                                option value="2" selected[f.tx_type == "2"] { "2 — EIP-1559" }
                                option value="3" selected[f.tx_type == "3"] { "3 — EIP-4844 Blob" }
                                option value="4" selected[f.tx_type == "4"] { "4 — EIP-7702 Set-Code" }
                            }
                        }
                        div {
                            div class="stat-label" { "Status" }
                            select name="status" class="fn-input" {
                                option value="" selected[f.status.is_empty()] { "Any" }
                                option value="success" selected[f.status == "success"] { "Success" }
                                option value="failed" selected[f.status == "failed"] { "Failed / Reverted" }
                            }
                        }
                        div {
                            div class="stat-label" { "Min ETH" }
                            input name="min_eth" type="text" class="fn-input" value=(f.min_eth) placeholder="0.0";
                        }
                        div {
                            div class="stat-label" { "Max ETH" }
                            input name="max_eth" type="text" class="fn-input" value=(f.max_eth) placeholder="100.0";
                        }
                        div {
                            div class="stat-label" { "From Block" }
                            input name="from_block" type="text" class="fn-input" value=(f.from_block) placeholder="Block #";
                        }
                        div {
                            div class="stat-label" { "To Block" }
                            input name="to_block" type="text" class="fn-input" value=(f.to_block) placeholder="Block #";
                        }
                    }
                    div style="display:flex;gap:10px;" {
                        button type="submit" class="fn-btn" style="margin:0;" { "Apply Filters" }
                        a href="/advanced-filter" class="icon-btn" { "Reset" }
                    }
                }
            }

            div class="card" {
                div class="card-header" {
                    span { "Matching Transactions (" (items.len()) ")" }
                    a href=(csv_qs) class="xsmall" { "Download CSV" }
                }
                (tx_table(items, None))
            }
        }
    };
    page_shell("Advanced Filter", stats, "txs", true, body)
}

pub fn push_tx_page(stats: &ChainStats) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" { "Broadcast Raw Transaction (/pushTx)" }
                    p class="muted small" {
                        "Submit a signed hex-encoded Ethereum transaction directly to the connected ethrex execution node via "
                        code { "eth_sendRawTransaction" } "."
                    }
                }
            }
            div class="card card-body" style="max-width:780px;" {
                form onsubmit="event.preventDefault(); broadcastRawTx(this)" {
                    div style="margin-bottom:12px;" {
                        div class="stat-label" { "Signed Transaction Hex (0x...)" }
                        textarea name="raw_tx" rows="6" class="fn-input" required
                            placeholder="0x02f8720180843b9aca008504a817c80082520894..."
                            style="resize:vertical;font-family:var(--font-mono);font-size:0.8rem;" {}
                    }
                    button type="submit" class="fn-btn" { "Broadcast Transaction →" }
                }
                div id="pushtx-output" style="margin-top:14px;" {}
            }
        }
    };
    page_shell("Broadcast Raw Transaction", stats, "apis", true, body)
}

pub fn opcode_tool_page(stats: &ChainStats, prefill_addr: Option<&str>) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="page-header" {
                div {
                    h1 class="page-title" { "Bytecode to Opcode Disassembler" }
                    p class="muted small" {
                        "Disassemble any raw EVM bytecode or deployed contract address into Cancun / Pectra opcodes (including PUSH0, TLOAD, TSTORE, MCOPY, BLOBHASH, BLOBBASEFEE)."
                    }
                }
            }

            div class="feed-grid" {
                div class="card card-body" {
                    form onsubmit="event.preventDefault(); runDisassemble(this)" {
                        div style="margin-bottom:12px;" {
                            div class="stat-label" { "Contract Address (Optional — fetches live bytecode from ethrex)" }
                            input name="address" type="text" class="fn-input"
                                value=(prefill_addr.unwrap_or(""))
                                placeholder="0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2";
                        }
                        div style="margin-bottom:12px;" {
                            div class="stat-label" { "Or Paste Raw EVM Bytecode Hex" }
                            textarea name="bytecode" rows="8" class="fn-input"
                                placeholder="0x60806040525f5c4af3..."
                                style="resize:vertical;font-family:var(--font-mono);font-size:0.78rem;" {}
                        }
                        button type="submit" class="fn-btn" { "Disassemble Opcodes →" }
                    }
                }

                div class="card card-body" {
                    div style="font-weight:700;margin-bottom:10px;" { "Disassembled EVM Instructions" }
                    div id="opcode-output" {
                        p class="muted small" {
                            "Provide a deployed contract address or paste hex bytecode and click \"Disassemble Opcodes\"."
                        }
                    }
                }
            }
        }
    };
    page_shell("Bytecode Opcode Disassembler", stats, "apis", true, body)
}

/// A page that only says something about what was asked for.
pub fn notice_page(stats: &ChainStats, title: &str, text: &str) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="card card-body" style="margin-top:32px;text-align:center;padding:48px 24px;" {
                h1 class="page-title" style="justify-content:center;margin-bottom:10px;" { (title) }
                p class="muted" { (text) }
            }
        }
    };
    page_shell(title, stats, "", true, body)
}

/// The node, or the index, could not answer. Never shown for something that does not exist.
pub fn unavailable_page(stats: &ChainStats, what: &str, reason: &str) -> HtmlPage {
    let body = html! {
        div class="container" {
            div class="card card-body" style="margin-top:32px;text-align:center;padding:48px 24px;" {
                h1 class="page-title" style="justify-content:center;margin-bottom:10px;" { (what) " is not available" }
                p class="muted" { code { (reason) } }
                a href="/" class="icon-btn" style="margin-top:12px;" { "Back to Home" }
            }
        }
    };
    page_shell("Not Available", stats, "", true, body)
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

#[cfg(test)]
mod tests {
    #[test]
    fn forms_do_not_wait_for_a_promise_to_cancel_the_submission() {
        // The handlers are async, so `return handler(this)` returns a promise, which counts as
        // true and lets the browser reload the page.
        let source = include_str!("pages.rs");
        let attribute = ["onsubmit", "="].concat();
        let forms: Vec<_> = source.lines().filter(|l| l.contains(&attribute)).collect();
        assert_eq!(forms.len(), 6);
        for form in forms {
            assert!(form.contains("event.preventDefault(); "), "{form}");
            assert!(!form.contains("return "), "{form}");
        }
    }
}
