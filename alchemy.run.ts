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
      workersDev: stage !== "prod",
      routes:
        stage === "prod"
          ? [
              { pattern: "osbyrne.me/gotham", zoneId: "0cb5a43c6c2deaef9350d35778c30df4" },
              { pattern: "osbyrne.me/gotham/*", zoneId: "0cb5a43c6c2deaef9350d35778c30df4" },
            ]
          : [],
      command: "bun run landing:build",
      outdir: ".output/landing",
      assets: {
        htmlHandling: "auto-trailing-slash",
        notFoundHandling: "none",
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
      url: stage === "prod" ? "https://osbyrne.me/gotham/" : site.url,
    };
  }),
);
