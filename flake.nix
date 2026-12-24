{
  description = "Gotham development environment";

  inputs = {
    nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.zst";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
    git-hooks.url = "github:cachix/git-hooks.nix";
    git-hooks.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      git-hooks,
      ...
    }:
    let
      systems = [
        "aarch64-darwin"
        "x86_64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          let
            pkgs = import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            };
            rust = pkgs.rust-bin.stable."1.99.1".minimal.override {
              extensions = [
                "clippy"
                "rustfmt"
                "rust-src"
              ];
            };
          in
          f {
            inherit
              system
              pkgs
              rust
              ;
          }
        );
    in
    {
      packages.aarch64-darwin.default =
        nixpkgs.legacyPackages.aarch64-darwin.callPackage ./blood/desktop
          { };

      packages.aarch64-darwin.default-bin =
        nixpkgs.legacyPackages.aarch64-darwin.callPackage ./blood/desktop/prebuilt.nix
          { };

      checks = forAllSystems (
        {
          system,
          pkgs,
          rust,
        }:
        {
          landing-git-hooks = import ./landing/git-hooks.nix {
            inherit
              pkgs
              git-hooks
              system
              rust
              ;
            src = self;
            includeNodeModulesHooks = false;
          };
        }
        // nixpkgs.lib.optionalAttrs (system == "aarch64-darwin") {
          gotham-bin-updates = pkgs.callPackage ./blood/desktop/check-updates.nix {
            app = self.packages.${system}.default-bin;
          };
          gotham-nix-updates = pkgs.callPackage ./blood/desktop/check-updates.nix {
            app = self.packages.${system}.default;
          };
        }
      );

      devShells = forAllSystems (
        {
          system,
          pkgs,
          rust,
        }:
        let
          landingHooks = import ./landing/git-hooks.nix {
            inherit
              pkgs
              git-hooks
              system
              rust
              ;
            src = self;
            includeNodeModulesHooks = true;
          };
        in
        {
          default = pkgs.mkShellNoCC {
            packages = [
              rust
              pkgs.bun
              pkgs.oxlint
              pkgs.oxfmt
            ]
            ++ landingHooks.enabledPackages;
            RUST_SRC_PATH = "${rust}/lib/rustlib/src/rust/library";
            shellHook = ''
              ${landingHooks.shellHook}
            '';
          };
        }
      );
    };
}
