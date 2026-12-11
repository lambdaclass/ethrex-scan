{
  description = "ethrex-scan: Ultra-fast open-source Ethereum block explorer powered by ethrex";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
      in
      {
        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = "ethrex-scan";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          meta = with pkgs.lib; {
            description = "Ultra-fast open-source Ethereum block explorer powered by ethrex";
            license = with licenses; [ mit asl20 ];
            mainProgram = "ethrex-scan";
          };
        };

        apps.default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/ethrex-scan";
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
            echo "Run: cargo run -- --ethrex-rpc http://127.0.0.1:8545"
          '';
        };
      }
    );
}
