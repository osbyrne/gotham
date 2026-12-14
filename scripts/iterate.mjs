import { spawn } from "node:child_process";
import { globSync } from "node:fs";
import { relative } from "node:path";
import { homedir } from "node:os";
import { setTimeout as delay } from "node:timers/promises";
import { createServer } from "vite";
import { createServer as createExtensionServer } from "wxt";

const api = "http://127.0.0.1:" + (process.env.GOTHAM_PORT || 4781);
const url = "http://127.0.0.1:1420";
const children = new Set();

function run(command, ...args) {
  const child = spawn(command, args, { stdio: "inherit", detached: true });
  children.add(child);
  child.done = new Promise((resolve) =>
    child.once("exit", (code) => {
      children.delete(child);
      resolve(code);
    }),
  );
  return child;
}

function stop(child) {
  if (children.has(child)) process.kill(-child.pid, "SIGTERM");
}

process.on("exit", () => children.forEach(stop));
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => process.exit(0));
}

const vite = await createServer({
  server: {
    cors: false,
    proxy: {
      "/api/": {
        target: api,
        changeOrigin: true,
        configure(proxy) {
          proxy.on("proxyReq", (out, req) => {
            if (req.headers.origin === url) out.setHeader("origin", api);
          });
        },
      },
    },
  },
});
await vite.listen();
vite.printUrls();
const waiting = new Set(["desktop", "web"]);
vite.ws.on("gotham:plan-rendered", (surface) => {
  if (waiting.delete(surface))
    console.log(`Gotham plan rendered in ${surface}`);
});

let backend;
async function rebuild() {
  const build = run("cargo", "build", "--locked", "--bin", "gotham");
  if ((await build.done) !== 0) {
    if (!backend) throw Error("Initial Gotham build failed");
    return;
  }
  if (backend) {
    stop(backend);
    await backend.done;
  }
  backend = run("target/debug/gotham");
  for (let i = 0; i < 100; i++) {
    await delay(100);
    if (!children.has(backend)) throw Error("Gotham server exited");
    if (
      await fetch(api).then(
        () => true,
        () => false,
      )
    ) {
      vite.ws.send({ type: "full-reload" });
      return;
    }
  }
  throw Error("Gotham server did not start");
}

let pending = rebuild();
let timer;
vite.watcher.add(["src", "Cargo.toml", "Cargo.lock"]);
vite.watcher.on("all", (_, file) => {
  if (
    !/^(src\/.*\.rs|Cargo\.toml|Cargo\.lock)$/.test(
      relative(process.cwd(), file),
    )
  )
    return;
  clearTimeout(timer);
  timer = setTimeout(() => {
    pending = pending.then(rebuild);
  }, 200);
});
await pending;

const chrome =
  process.env.GOTHAM_CHROME ||
  globSync(
    homedir() +
      "/Library/Caches/ms-playwright/chromium-*/chrome-mac-*/*.app/Contents/MacOS/Google Chrome for Testing",
  )
    .sort()
    .at(-1) ||
  "";
const desktop = run(
  "bunx",
  "tauri",
  "dev",
  "--config",
  JSON.stringify({ build: { beforeDevCommand: null } }),
);
if (!chrome) throw Error("Set GOTHAM_CHROME to a Chrome for Testing binary");
const extension = await createExtensionServer({ webExt: { disabled: true } });
function launchBrowser() {
  return run(
    chrome,
    "--no-first-run",
    "--no-default-browser-check",
    "--user-data-dir=" + homedir() + "/Library/Caches/GothamDev",
    "--load-extension=" + process.cwd() + "/browser-dist-dev",
    url,
  );
}
let reconnect;
extension.ws.on("wxt:background-initialized", () => {
  clearTimeout(reconnect);
  console.log("Gotham extension connected");
});
await extension.start();
let browser = launchBrowser();
setTimeout(() => {
  if (waiting.size)
    console.warn(`Still waiting for the plan in ${[...waiting].join(", ")}`);
}, 15000);
async function restartBrowser() {
  stop(browser);
  await browser.done;
  browser = launchBrowser();
}
extension.restartBrowser = restartBrowser;
// Chrome can unload a command-line extension on runtime.reload().
const reload = extension.reloadExtension.bind(extension);
extension.reloadExtension = () => {
  clearTimeout(reconnect);
  reconnect = setTimeout(restartBrowser, 1800);
  return reload();
};
process.exit((await desktop.done) ?? 1);
