use ethrex_scan_primitives::{Address, Block, H256, TokenStandard, TokenTransfer, Transaction};

/// Block `number` with one transaction that moves one token. The child of the block before it.
pub fn block_with_transfer(number: u64, fork: u8) -> (Block, Vec<Transaction>) {
    let id_at = |kind: u8, number: u64| {
        let mut h = [fork; 32];
        h[0] = kind;
        h[24..].copy_from_slice(&number.to_be_bytes());
        H256(h)
    };
    let id = |kind| id_at(kind, number);
    let (from, to) = (Address([1; 20]), Address([2; 20]));
    let tx = Transaction {
        hash: id(2),
        block_number: number,
        block_hash: id(1),
        tx_index: 0,
        timestamp: 86_400,
        tx_type: 2,
        from,
        to: Some(to),
        created_contract: None,
        value_wei: 1,
        gas_limit: 2,
        gas_used: 1,
        gas_price: 1,
        effective_gas_price: 1,
        max_fee_per_gas: None,
        max_priority_fee_per_gas: None,
        nonce: number,
        input: vec![],
        method_selector: None,
        method_name: "Transfer".to_string(),
        action_summary: None,
        status: Some(true),
        blob_versioned_hashes: vec![],
        authorization_list: vec![],
        logs: vec![],
        token_transfers: vec![TokenTransfer {
            standard: TokenStandard::Erc20,
            token_address: Address([7; 20]),
            from,
            to,
            amount_hex: "0x1".to_string(),
            token_id_hex: None,
            block_number: number,
            tx_hash: id(2),
            log_index: 0,
            timestamp: 86_400,
        }],
    };
    let block = Block {
        number,
        hash: id(1),
        parent_hash: number
            .checked_sub(1)
            .map_or(H256::ZERO, |parent| id_at(1, parent)),
        state_root: H256::ZERO,
        timestamp: 86_400,
        miner: Address::ZERO,
        gas_limit: 2,
        gas_used: 1,
        base_fee_per_gas: Some(1),
        blob_gas_used: None,
        excess_blob_gas: None,
        size: 1,
        extra_data: vec![],
        tx_count: 1,
        withdrawals_count: 0,
        total_fees_wei: 1,
        burnt_fees_wei: 1,
        tx_hashes: vec![tx.hash],
    };
    (block, vec![tx])
}
