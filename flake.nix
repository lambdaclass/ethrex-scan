{
  description = "ethrex-scan: Ultra-fast open-source Ethereum block explorer powered by ethrex & ethlambda";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };

        ethrexScan = pkgs.rustPlatform.buildRustPackage {
          pname = "ethrex-scan";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          meta = with pkgs.lib; {
            description = "Ultra-fast open-source Ethereum block explorer powered by ethrex & ethlambda";
            license = with licenses; [ mit asl20 ];
            mainProgram = "ethrex-scan";
          };
        };

        testnetRunner = pkgs.writeShellApplication {
          name = "ethrex-scan-testnet";
          runtimeInputs = with pkgs; [ bash coreutils curl ethrexScan ];
          text = ''
            export ETHREX_SCAN_BIN="${ethrexScan}/bin/ethrex-scan"
            export GENESIS_PATH="${./testnet/genesis.json}"
            exec bash "${./testnet/run-testnet.sh}" "$@"
          '';
        };

        mainnetRunner = pkgs.writeShellApplication {
          name = "ethrex-scan-mainnet";
          runtimeInputs = [ ethrexScan ];
          text = ''
            exec "${ethrexScan}/bin/ethrex-scan" \
              --bind "''${ETHREX_SCAN_BIND:-127.0.0.1:3000}" \
              --ethrex-rpc "''${ETHREX_RPC_URL:-https://ethereum-rpc.publicnode.com}" \
              --ethlambda-beacon "''${ETHLAMBDA_BEACON_URL:-https://ethereum-beacon-api.publicnode.com}" \
              "$@"
          '';
        };
      in
      {
        packages = {
          default = ethrexScan;
          ethrex-scan = ethrexScan;
          testnet = testnetRunner;
          mainnet = mainnetRunner;
        };

        apps = {
          default = {
            type = "app";
            program = "${ethrexScan}/bin/ethrex-scan";
          };
          testnet = {
            type = "app";
            program = "${testnetRunner}/bin/ethrex-scan-testnet";
          };
          mainnet = {
            type = "app";
            program = "${mainnetRunner}/bin/ethrex-scan-mainnet";
          };
        };

        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            rustc
            cargo
            clippy
            rustfmt
            rust-analyzer
            pkg-config
            postgresql
            clickhouse
            curl
            jq
          ];

          RUST_LOG = "info,ethrex_scan=debug";

          shellHook = ''
            echo "ethrex-scan dev shell ready (rustc $(rustc --version))"
            echo "  Local private ethrex testnet : ./testnet/run-testnet.sh   (or: nix run .#testnet)"
            echo "  Live Mainnet preview         : nix run .#mainnet"
            echo "  Full Docker Mainnet stack    : ETHREX_NETWORK=mainnet docker compose up -d"
            echo "  Docker private testnet stack : docker compose -f docker-compose.testnet.yml up -d"
          '';
        };
      }
    );
}
