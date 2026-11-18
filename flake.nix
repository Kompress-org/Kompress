{
  description = "Komp AC - Kompress Accounting";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    # Verus, the verifier for ledger-core. Keep this rev equal to the vstd
    # revision in ledger-core/Cargo.toml.
    verus-src = {
      url = "github:verus-lang/verus/a0c23e842b787e45332b713a0ff48dc17510a555";
      flake = false;
    };
  };

  outputs = { self, nixpkgs, flake-utils, rust-overlay, verus-src }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
        portableServer = import ./packaging/musl {
          inherit pkgs;
          source = self;
          version = "0.8.41";
        };
        # Verus, the verifier for ledger-core's proofs, built from the pinned
        # `verus-src` input with the Rust toolchain that source pins.
        verusPkgs = import nixpkgs {
          inherit system;
          overlays = [ rust-overlay.overlays.default ];
        };
        verus =
        let
          toolchainVersion =
            (builtins.fromTOML (builtins.readFile "${verus-src}/rust-toolchain.toml")).toolchain.channel;
          toolchainTriple = "${toolchainVersion}-${verusPkgs.stdenv.hostPlatform.rust.rustcTargetSpec}";

          rustToolchain = verusPkgs.rust-bin.stable.${toolchainVersion}.minimal.override {
            extensions = [ "rust-src" "rustfmt" "rustc-dev" "llvm-tools" ];
          };

          rustPlatform = verusPkgs.makeRustPlatform {
            cargo = rustToolchain;
            rustc = rustToolchain;
          };

          # Verus's build.rs asks rustup for the active toolchain and has no switch to
          # skip it, so this stub answers that one question.
          fakeRustup = verusPkgs.writeShellScriptBin "rustup" ''
            if [ "$1" = "show" ] && [ "$2" = "active-toolchain" ]; then
              echo "${toolchainTriple} (env override)"
              exit 0
            fi
            echo "fake rustup: unsupported invocation: $@" >&2
            exit 1
          '';

          env = {
            VERUS_Z3_PATH = "${verusPkgs.z3}/bin/z3";
            VARGO_TOOLCHAIN = toolchainTriple;
            VERUS_USE_RUSTUP = "0";
          };

          verus = rustPlatform.buildRustPackage ({
            pname = "verus";
            version = "unstable-${verus-src.shortRev or "dirty"}";
            src = verus-src;

            cargoRoot = "source";
            cargoLock = {
              lockFile = "${verus-src}/source/Cargo.lock";
              outputHashes = {
                "getopts-0.2.21" = "sha256-N/QJvyOmLoU5TabrXi8i0a5s23ldeupmBUzP8waVOiU=";
              };
            };

            nativeBuildInputs = [ verusPkgs.python3 verusPkgs.pkg-config verusPkgs.gitMinimal verusPkgs.makeWrapper fakeRustup ];
            buildInputs = [ verusPkgs.z3 verusPkgs.openssl ];

            # Verus builds its tools first, then uses its own cargo-verus to build and
            # verify vstd. Its build scripts read the git revision, hence the repository.
            buildPhase = ''
              runHook preBuild
              git init -q .
              git -c user.email=nix@build.local -c user.name=nix add -A
              git -c user.email=nix@build.local -c user.name=nix commit -q -m "nix build" --allow-empty
              cd source
              cargo build --release --offline
              cargo run --release --offline -p cargo-verus -- \
                build --release --manifest-path vstd/Cargo.toml
              cd ..
              runHook postBuild
            '';

            # `verus` finds vstd's artifacts next to its own binary, so the release tree
            # stays whole.
            installPhase = ''
              runHook preInstall
              mkdir -p $out/opt/verus $out/bin
              cp -r source/target-verus/release/. $out/opt/verus/
              for tool in verus cargo-verus; do
                makeWrapper $out/opt/verus/$tool $out/bin/$tool \
                  --set VERUS_Z3_PATH "${verusPkgs.z3}/bin/z3" \
                  --set VERUS_USE_RUSTUP "0"
              done
              runHook postInstall
            '';

            doCheck = false;
            auditable = false;
          } // env);
        in
        {
          inherit verus;

          shell = verusPkgs.mkShell ({
            packages = [ rustToolchain verus verusPkgs.z3 fakeRustup ];
          } // env);
        };
      in
      {
        packages = pkgs.lib.optionalAttrs (system == "x86_64-linux") {
          portable-server = portableServer;
        } // {
          verus = verus.verus;
        };

        # `nix develop .#verus`: verus, cargo-verus and Z3 for checking
        # ledger-core's proofs.
        devShells.verus = verus.shell;

        devShells.default = pkgs.mkShell {
          # Runtime libraries needed by the Slint/Winit desktop client.
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [
            pkgs.openssl
            pkgs.dbus
            pkgs.fontconfig
            pkgs.libx11
            pkgs.libxcursor
            pkgs.libxi
            pkgs.libxrandr
            pkgs.libxext
            pkgs.libxkbcommon
          ];

          # Keep font discovery deterministic when running the prebuilt GUI.
          FONTCONFIG_FILE = "${pkgs.fontconfig.out}/etc/fonts/fonts.conf";
          FONTCONFIG_PATH = "${pkgs.fontconfig.out}/etc/fonts";

          buildInputs = with pkgs; [
            mermaid-cli
            # Rust toolchain
            rustc
            cargo
            rustfmt
            clippy
            cargo-watch
	    rust-analyzer
	    cargo-tarpaulin
	    cargo-flamegraph
	    rust-code-analysis

            # Load testing and system monitoring
            ghz
            k6
            sysstat

            # C build tools (for your linker issue)
            gcc
            binutils
            # Fast linker (lld) for quicker dev rebuilds
            lld
            pkg-config
            dbus
            
            # OpenSSL for crypto dependencies
            openssl
            openssl.dev
            
            # PostgreSQL for sqlx
            postgresql
            sqlx-cli
            
            # Protocol Buffers compiler for gRPC
            protobuf
            protoc-gen-doc
	    buf
          ];

          shellHook = ''
            export PKG_CONFIG_PATH="${pkgs.openssl.dev}/lib/pkgconfig:$PKG_CONFIG_PATH"
            export OPENSSL_DIR="${pkgs.openssl.dev}"
            export OPENSSL_LIB_DIR="${pkgs.openssl.out}/lib"
            export OPENSSL_INCLUDE_DIR="${pkgs.openssl.dev}/include"
            echo "🦀 Rust development environment loaded"
            echo "OpenSSL and PostgreSQL available"
          '';
        };
      }
    );
}
