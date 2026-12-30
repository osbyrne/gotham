import { join, normalize, resolve } from "node:path";
import { Effect } from "effect";

const OUT_DIR = resolve(import.meta.dir, "../.output/landing");
const PORT = Number(process.env.GOTHAM_LANDING_PORT || "4179");
const HOSTNAME = process.env.GOTHAM_LANDING_HOST || "127.0.0.1";

const CSP =
  "default-src 'self'; connect-src 'self' blob: https://api.github.com; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'";

function safeAssetPath(pathname: string): string | null {
  const rel = pathname === "/gotham/" ? "gotham/index.html" : pathname.replace(/^\/+/, "");
  const normalized = normalize(rel);
  if (normalized.startsWith("..") || normalized.includes("\0")) return null;
  const full = resolve(OUT_DIR, normalized);
  if (!full.startsWith(OUT_DIR)) return null;
  return full;
}

const serveLanding = Effect.scoped(
  Effect.gen(function* () {
    const server = yield* Effect.acquireRelease(
      Effect.sync(() =>
        Bun.serve({
          hostname: HOSTNAME,
          port: PORT,
          async fetch(req) {
            const url = new URL(req.url);
            if (url.pathname === "/" || url.pathname === "/gotham") return Response.redirect(new URL("/gotham/", url));
            const target = safeAssetPath(url.pathname);
            if (!target) return new Response("Bad Request", { status: 400 });

            const file = Bun.file(target);
            if (!(await file.exists())) {
              const fallback = Bun.file(join(OUT_DIR, "gotham/index.html"));
              if (url.pathname === "/gotham/" && (await fallback.exists())) {
                return new Response(fallback, {
                  headers: {
                    "Cache-Control": "no-cache",
                    "Content-Security-Policy": CSP,
                  },
                });
              }
              return new Response("Not Found", { status: 404 });
            }

            const immutable = url.pathname.startsWith("/gotham/assets/");
            return new Response(file, {
              headers: {
                "Cache-Control": immutable ? "public, max-age=31536000, immutable" : "no-cache",
                "Content-Security-Policy": CSP,
              },
            });
          },
        }),
      ),
      (srv) => Effect.sync(() => srv.stop(true)),
    );

    yield* Effect.logInfo(`Gotham landing page listening at ${server.url.href}`);
    yield* Effect.never;
  }),
);

Effect.runPromise(serveLanding).catch((err) => {
  console.error(err);
  process.exit(1);
});
