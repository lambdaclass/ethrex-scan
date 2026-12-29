use crate::abi::function_selector;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Signatures of common functions, so calls to unverified contracts decode without asking a
/// signature database.
const SIGNATURES: &[&str] = &[
    // ERC-20, ERC-2612, WETH
    "name()",
    "symbol()",
    "decimals()",
    "totalSupply()",
    "balanceOf(address)",
    "allowance(address,address)",
    "approve(address,uint256)",
    "transfer(address,uint256)",
    "transferFrom(address,address,uint256)",
    "permit(address,address,uint256,uint256,uint8,bytes32,bytes32)",
    "nonces(address)",
    "deposit()",
    "withdraw(uint256)",
    // ERC-721, ERC-1155, ERC-165
    "ownerOf(uint256)",
    "safeTransferFrom(address,address,uint256)",
    "safeTransferFrom(address,address,uint256,bytes)",
    "safeTransferFrom(address,address,uint256,uint256,bytes)",
    "safeBatchTransferFrom(address,address,uint256[],uint256[],bytes)",
    "setApprovalForAll(address,bool)",
    "isApprovedForAll(address,address)",
    "onERC721Received(address,address,uint256,bytes)",
    "onERC1155Received(address,address,uint256,uint256,bytes)",
    "supportsInterface(bytes4)",
    // Proxies and access control
    "implementation()",
    "owner()",
    "hasRole(bytes32,address)",
    "isValidSignature(bytes32,bytes)",
    // Uniswap
    "getReserves()",
    "token0()",
    "token1()",
    "slot0()",
    "swap(uint256,uint256,address,bytes)",
    "swap(address,bool,int256,uint160,bytes)",
    "uniswapV3SwapCallback(int256,int256,bytes)",
    "execute(bytes,bytes[],uint256)",
    "multicall(bytes[])",
    "multicall(uint256,bytes[])",
    // Oracles and flash loans
    "latestAnswer()",
    "latestRoundData()",
    "getAssetPrice(address)",
    "flashLoan(address,address[],uint256[],bytes)",
];

/// The signature of a well-known function.
pub fn known_function_signature(selector: [u8; 4]) -> Option<&'static str> {
    static BY_SELECTOR: LazyLock<HashMap<[u8; 4], &'static str>> = LazyLock::new(|| {
        SIGNATURES
            .iter()
            .map(|s| (function_selector(s), *s))
            .collect()
    });
    BY_SELECTOR.get(&selector).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_functions_by_selector() {
        assert_eq!(
            known_function_signature([0xa9, 0x05, 0x9c, 0xbb]),
            Some("transfer(address,uint256)")
        );
        assert_eq!(known_function_signature([0; 4]), None);
    }
}
