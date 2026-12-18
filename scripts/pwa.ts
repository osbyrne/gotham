const files = new Set([
  "index.html",
  "app.js",
  "style.css",
  "sw.js",
  "manifest.webmanifest",
  "192.png",
  "512.png",
]);
const server = Bun.serve({
  hostname: "127.0.0.1",
  port: 4178,
  async fetch(req) {
    const path = new URL(req.url).pathname;
    if (
      req.method === "POST" &&
      ["/mobile/meals", "/mobile/sleep"].includes(path)
    ) {
      const authorization = req.headers.get("authorization");
      if (!authorization) return new Response(null, { status: 401 });
      try {
        return await fetch(
          "http://127.0.0.1:" +
            (process.env.GOTHAM_MOBILE_PORT || "4784") +
            path,
          {
            method: "POST",
            headers: { authorization, "Content-Type": "application/json" },
            body: await req.arrayBuffer(),
            redirect: "error",
            signal: AbortSignal.timeout(20000),
          },
        );
      } catch {
        return new Response(null, { status: 503 });
      }
    }
    const file = path === "/" ? "index.html" : path.slice(1);
    if (!files.has(file)) return new Response(null, { status: 404 });
    return new Response(Bun.file(import.meta.dir + "/../.output/journal/" + file), {
      headers: {
        "Cache-Control": "no-cache",
        "Content-Security-Policy":
          "default-src 'self'; img-src 'self' data: blob:; frame-ancestors 'none'; base-uri 'none'",
      },
    });
  },
});
console.log(server.url.href);
