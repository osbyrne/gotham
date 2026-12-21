import * as Cloudflare from "@alchemy.run/cloudflare";
import * as Alchemy from "alchemy";
import * as Effect from "effect/Effect";

export default Alchemy.Stack(
  "gotham-landing",
  {
    providers: Cloudflare.providers(),
    state: Cloudflare.state(),
  },
  Effect.gen(function* () {
    const stage = yield* Alchemy.Stage;
    const site = yield* Cloudflare.Website.StaticSite("Landing", {
      name: stage === "prod" ? "gotham" : `gotham-${stage}`,
      command: "bun run landing:build",
      outdir: ".output/landing",
      workersDev: true,
      assets: {
        htmlHandling: "auto-trailing-slash",
        notFoundHandling: "single-page-application",
      },
      memo: {
        include: ["landing/**", "vite.landing.ts", "package.json", "tsconfig.json"],
        lockfile: true,
      },
      dev: {
        command: "bun run landing:dev",
        url: "http://127.0.0.1:4179",
      },
    });

    return {
      url: site.url,
    };
  }),
);
