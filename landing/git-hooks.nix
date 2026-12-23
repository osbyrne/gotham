{
  pkgs,
  git-hooks,
  system,
  rust ? null,
  src ? ./..,
  includeNodeModulesHooks ? true,
}:
let
  landingTriggerFiles = "^(landing/|vite\\.landing\\.ts$|alchemy\\.run\\.ts$|scripts/(landing|screenshots)\\.ts$|package\\.json$|bun\\.lock$)";
  jsExcludes = [
    "^mobile/"
    "^dist/"
    "^browser-dist/"
    "^browser-dist-dev/"
    "^\\.wxt/"
    "^\\.output/"
  ];
in
git-hooks.lib.${system}.run {
  inherit src;
  hooks = {
    nixfmt.enable = true;
    check-merge-conflicts.enable = true;

    oxfmt = {
      enable = true;
      package = pkgs.oxfmt;
      excludes = jsExcludes;
    };

    oxlint = {
      enable = true;
      package = pkgs.oxlint;
      excludes = jsExcludes;
      settings = {
        deny = [ "correctness" ];
      };
    };

    landing-typescript = {
      enable = includeNodeModulesHooks;
      name = "landing-typescript";
      description = "Type-check landing page with TypeScript";
      entry = "${pkgs.bun}/bin/bun x tsc -p landing/tsconfig.json --noEmit";
      files = landingTriggerFiles;
      pass_filenames = false;
    };

    landing-tests = {
      enable = includeNodeModulesHooks;
      name = "landing-tests";
      description = "Run landing page unit and Effect UI SSR tests";
      entry = "${pkgs.bun}/bin/bun test landing";
      files = landingTriggerFiles;
      pass_filenames = false;
    };
  }
  // pkgs.lib.optionalAttrs (rust != null) {
    cargo-fmt = {
      enable = true;
      name = "cargo fmt";
      entry = "${rust}/bin/cargo fmt --all -- --check";
      files = "\\.rs$";
      pass_filenames = false;
    };

    cargo-clippy = {
      enable = true;
      name = "cargo clippy";
      entry = "${rust}/bin/cargo clippy --all-targets --locked -- -D warnings";
      files = "\\.rs$|Cargo\\.(toml|lock)$";
      pass_filenames = false;
    };
  };
}
