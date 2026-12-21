{
  pkgs,
  git-hooks,
  system,
  src ? ./..,
  includeNodeModulesHooks ? true,
}:
let
  landingFiles = "^(landing/|vite\\.landing\\.ts$|alchemy\\.run\\.ts$|scripts/(landing|screenshots)\\.ts$)";
  landingTriggerFiles = "^(landing/|vite\\.landing\\.ts$|alchemy\\.run\\.ts$|scripts/(landing|screenshots)\\.ts$|package\\.json$|bun\\.lock$)";
in
git-hooks.lib.${system}.run {
  inherit src;
  hooks = {
    oxfmt = {
      enable = true;
      name = "landing-oxfmt";
      package = pkgs.oxfmt;
      files = landingFiles;
    };

    oxlint = {
      enable = true;
      name = "landing-oxlint";
      package = pkgs.oxlint;
      files = landingFiles;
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
  };
}
