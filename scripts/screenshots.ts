import { mkdir } from "node:fs/promises";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dir, "..");
const DIST_DIR = join(ROOT, "dist");
const JOURNAL_DIR = join(ROOT, ".output/journal");
const OUT_DIR = join(ROOT, "landing/public/screenshots");

function findChrome(): string {
  if (process.env.GOTHAM_CHROME) return process.env.GOTHAM_CHROME;
  const cache = join(homedir(), "Library/Caches/ms-playwright");
  const glob = new Bun.Glob("chromium-*/chrome-mac*/**/Google Chrome for Testing");
  for (const match of glob.scanSync({ cwd: cache, absolute: true })) {
    return match;
  }
  const fallback = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
  if (Bun.file(fallback).size > 0) return fallback;
  throw new Error("Chrome binary not found. Set GOTHAM_CHROME.");
}

function localDayOffset(daysOffset: number): { day: number; until: number; isoDate: string } {
  const now = new Date();
  const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + daysOffset, 0, 0, 0, 0);
  const next = new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1, 0, 0, 0, 0);
  const pad = (n: number) => String(n).padStart(2, "0");
  return {
    day: Math.floor(d.getTime() / 1000),
    until: Math.floor(next.getTime() / 1000),
    isoDate: `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`,
  };
}

function mondayOfWeek(): string {
  const now = new Date();
  const dow = (now.getDay() + 6) % 7;
  return localDayOffset(-dow).isoDate;
}

function makeMealSvg(title: string, bg: string, accent: string, garnish: string): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 240" width="240" height="240">
  <rect width="240" height="240" fill="${bg}"/>
  <circle cx="120" cy="124" r="78" fill="#faf9f6" stroke="#e4e0d8" stroke-width="4"/>
  <circle cx="120" cy="124" r="62" fill="${accent}" opacity="0.22"/>
  <ellipse cx="106" cy="118" rx="34" ry="24" fill="${accent}"/>
  <circle cx="144" cy="134" r="22" fill="${garnish}"/>
  <circle cx="136" cy="96" r="14" fill="#e9c46a"/>
  <circle cx="92" cy="144" r="11" fill="#52b788"/>
  <text x="120" y="222" text-anchor="middle" font-family="Arial, sans-serif" font-size="11" fill="#555">${title}</text>
</svg>`;
}

function makeQrSvg(): string {
  const cells: string[] = [];
  const size = 21;
  const finder = (ox: number, oy: number) => {
    for (let y = 0; y < 7; y++) {
      for (let x = 0; x < 7; x++) {
        const border = x === 0 || y === 0 || x === 6 || y === 6;
        const inner = x >= 2 && x <= 4 && y >= 2 && y <= 4;
        if (border || inner) {
          cells.push(`<rect x="${ox + x}" y="${oy + y}" width="1" height="1"/>`);
        }
      }
    }
  };
  finder(0, 0);
  finder(14, 0);
  finder(0, 14);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const inFinder = (x < 8 && y < 8) || (x > 12 && y < 8) || (x < 8 && y > 12);
      if (inFinder) continue;
      if ((x * 13 + y * 29 + x * y * 7) % 11 < 5) {
        cells.push(`<rect x="${x}" y="${y}" width="1" height="1"/>`);
      }
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="-2 -2 25 25" width="160" height="160"><rect x="-2" y="-2" width="25" height="25" fill="#fff"/><g fill="#111">${cells.join("")}</g></svg>`;
}

function buildDemoState() {
  const today = localDayOffset(0);
  const yesterday = localDayOffset(-1);
  const tomorrow = localDayOffset(1);
  const week = mondayOfWeek();
  const prevWeek = localDayOffset(-7 - ((new Date().getDay() + 6) % 7)).isoDate;
  const nowSec = Math.floor(Date.now() / 1000);
  const focusStarted = nowSec - 18 * 60 - 24;

  const projects = [
    {
      name: "Essor",
      paused: 0,
      outcome: "Run 3 finance-lead discovery calls on order-to-payment reconciliation",
      status: "advanced",
      evidence: "2 calls completed; 3rd scheduled for Thursday with VP Finance at Atelier Nord.",
    },
    {
      name: "Helion",
      paused: 0,
      outcome: "Reproduce one real WarpX simulation benchmark end to end",
      status: "stalled",
      evidence: "Waiting on reference input deck from plasma physics group.",
    },
    {
      name: "WikiGems",
      paused: 0,
      outcome: "Verify idempotent retry handling for duplicate settlement events",
      status: "reached",
      evidence: "Replay suite added in PR #142; zero double-credit failures across 10k retries.",
    },
    {
      name: "UTXOwear",
      paused: 0,
      outcome: "Test two ad openings for the heavyweight tee launch",
      status: "unknown",
      evidence: "",
    },
    {
      name: "Personal",
      paused: 0,
      outcome: "Hold a 23:15 bedtime five nights in a row",
      status: "advanced",
      evidence: "4 of 5 nights under 23:25 via passive Android sleep log.",
    },
  ];

  const tasks = [
    {
      id: 1,
      title: "Prepare reconciliation question list for Atelier Nord call",
      project: "Essor",
      notes:
        "Focus on the last time a wire transfer failed to match an invoice. Ask who investigates mismatches and how long close gets delayed.",
      minutes: 30,
      due: today.isoDate,
      priority: 1,
      source: "Local",
      done: null,
      deferred: null,
      later: 0,
      paused: 0,
      decision: 0,
      answer: null,
      started: focusStarted,
      reason: "Active focus stays first, due today, and advances Essor's weekly outcome.",
    },
    {
      id: 2,
      title: "Decide whether Helion targets WarpX 25.04 or custom solver first",
      project: "Helion",
      notes:
        "Supporting WarpX 25.04 gives immediate external benchmarks, while a minimal custom solver removes CMake friction for two weeks.",
      minutes: 20,
      due: today.isoDate,
      priority: 1,
      source: "Local",
      done: null,
      deferred: null,
      later: 0,
      paused: 0,
      decision: 1,
      answer: null,
      started: null,
      reason: "Due today, marked priority, and unblocks stalled project Helion.",
    },
    {
      id: 3,
      title: "Ask an engineer for a sample WarpX workload",
      project: "Helion",
      notes: "Identify one WarpX user and ask for an input deck and expected diagnostics.",
      minutes: 15,
      due: null,
      priority: 0,
      source: "Local",
      done: null,
      deferred: null,
      later: 0,
      paused: 0,
      decision: 0,
      answer: null,
      started: null,
      reason: "Fits your 30 min window and boosts stalled project Helion.",
    },
    {
      id: 4,
      title: "Sketch two openings for heavyweight tee ad",
      project: "UTXOwear",
      notes:
        "Use the same print for both frames, then compare how quickly the fabric weight reads.",
      minutes: 25,
      due: tomorrow.isoDate,
      priority: 0,
      source: "Suggestion",
      done: null,
      deferred: null,
      later: 0,
      paused: 0,
      decision: 0,
      answer: null,
      started: null,
      reason: "Fits within 30 min and keeps UTXOwear moving.",
    },
    {
      id: 5,
      title: "Confirm invoice retry alert threshold with ops",
      project: "WikiGems",
      notes: "Check whether P99 retry latency over 4 seconds should page or log.",
      minutes: 15,
      due: null,
      priority: 0,
      source: "Chrome",
      done: null,
      deferred: null,
      later: 0,
      paused: 0,
      decision: 0,
      answer: null,
      started: null,
      reason: "Captured from browser tab; quick 15 min follow-up.",
    },
    {
      id: 6,
      title: "Audit duplicate settlement replay test suite",
      project: "WikiGems",
      notes: "Verified idempotency key constraint across concurrent webhook retries.",
      minutes: 45,
      due: null,
      priority: 1,
      source: "Local",
      done: `${today.isoDate} 10:42:00`,
      deferred: null,
      later: 0,
      paused: 0,
      decision: 0,
      answer: null,
      started: null,
      reason: "Completed today.",
    },
    {
      id: 7,
      title: "Choose local SQLite schema for offline journal sync",
      project: "Personal",
      notes: "Keep journal entries in IndexedDB on phone and upload-only to local LAN API.",
      minutes: 20,
      due: null,
      priority: 0,
      source: "Local",
      done: `${today.isoDate} 09:15:00`,
      deferred: null,
      later: 0,
      paused: 0,
      decision: 1,
      answer: "Use IndexedDB locally with idempotent upload-only sync over mobile.key.",
      started: null,
      reason: "Decision recorded today.",
    },
    {
      id: 8,
      title: "Draft vendor checklist for payment gateway fallback",
      project: "Essor",
      notes: "Review SEPA instant settlement failure modes.",
      minutes: 40,
      due: null,
      priority: 0,
      source: "Local",
      done: `${yesterday.isoDate} 17:10:00`,
      deferred: null,
      later: 0,
      paused: 0,
      decision: 0,
      answer: null,
      started: null,
      reason: "Completed yesterday.",
    },
  ];

  const planState = {
    added: 0,
    day: today.isoDate,
    week,
    plan: {
      id: 1,
      revision: 12,
      capacity: 30,
      checked: today.isoDate,
    },
    projects,
    tasks,
    ratings: [{ id: `${today.isoDate}/1`, review: "helpful", problem: null }],
    reviews: [
      { week, helpful: 9, unhelpful: 2, reviewed: 11 },
      { week: prevWeek, helpful: 12, unhelpful: 3, reviewed: 15 },
    ],
    progress: [
      { week, moving: 3, active: 5 },
      { week: prevWeek, moving: 4, active: 5 },
    ],
    proposals: [
      {
        experiment:
          "Timing issue reported twice: bundle non-urgent suggestions into the next check-in instead of prompting mid-afternoon.",
        days_reported: 2,
      },
    ],
  };

  // Build rich 24h calendar entries anchored to today's local midnight
  const baseDay = today.day;
  const h = (hours: number, mins = 0) => baseDay + Math.round(hours * 3600 + mins * 60);

  const calendarEntries = [
    {
      id: 101,
      start_ts: baseDay - 50 * 60, // 23:10 previous night
      end_ts: h(6, 55),
      category: "sleep",
      title: "Overnight sleep",
      project: "Personal",
      notes: "Passive Android sleep estimate · 7h 45m",
      source: "sleep_import",
    },
    {
      id: 102,
      start_ts: h(7, 15),
      end_ts: h(8, 0),
      category: "health",
      title: "Morning run & breakfast",
      project: "Personal",
      notes: "5.4 km easy pace + oats & eggs",
      source: "manual",
    },
    {
      id: 103,
      start_ts: h(8, 30),
      end_ts: h(10, 15),
      category: "focus",
      title: "Audit duplicate settlement replay test suite",
      project: "WikiGems",
      notes: "Focus session logged from Today",
      source: "focus",
    },
    {
      id: 104,
      start_ts: h(10, 25),
      end_ts: h(11, 10),
      category: "communication",
      title: "Atelier Nord intro & customer replies",
      project: "Essor",
      notes: "Linear + Mail",
      source: "manual",
    },
    {
      id: 105,
      start_ts: h(11, 15),
      end_ts: h(12, 30),
      category: "work",
      title: "WarpX build pipeline & benchmark review",
      project: "Helion",
      notes: "Terminal & Ghostty",
      source: "manual",
    },
    {
      id: 106,
      start_ts: h(12, 35),
      end_ts: h(13, 25),
      category: "rest",
      title: "Lunch & walk",
      project: "Personal",
      notes: "Salmon quinoa bowl",
      source: "manual",
    },
    {
      id: 107,
      start_ts: h(13, 35),
      end_ts: h(14, 15),
      category: "focus",
      title: "Prepare reconciliation question list for Atelier Nord call",
      project: "Essor",
      notes: "Active focus session",
      source: "focus",
    },
  ];

  // Add a few browser samples for browsing/work refinement
  const browserSamples: Array<{ minute: number; host: string }> = [];
  for (let m = Math.floor(h(11, 20) / 60); m < Math.floor(h(11, 45) / 60); m++) {
    browserSamples.push({ minute: m, host: "github.com" });
  }
  for (let m = Math.floor(h(13, 25) / 60); m < Math.floor(h(13, 34) / 60); m++) {
    browserSamples.push({ minute: m, host: "news.ycombinator.com" });
  }

  const meal1Iso = new Date(h(7, 45) * 1000).toISOString();
  const meal2Iso = new Date(h(12, 42) * 1000).toISOString();
  const sleep1Start = new Date((baseDay - 50 * 60) * 1000).toISOString();
  const sleep1End = new Date(h(6, 55) * 1000).toISOString();
  const sleep2Start = new Date((baseDay - 86400 - 38 * 60) * 1000).toISOString();
  const sleep2End = new Date((baseDay - 86400 + 7 * 3600 + 10 * 60) * 1000).toISOString();
  const sleep3Start = new Date((baseDay - 2 * 86400 - 20 * 60) * 1000).toISOString();
  const sleep3End = new Date((baseDay - 2 * 86400 + 6 * 3600 + 48 * 60) * 1000).toISOString();

  const healthState = {
    vision_provider: "gemini-2.5-flash (local key)",
    mobile_lan_url: "http://192.168.1.42:4784",
    mobile_pair_qr_svg: makeQrSvg(),
    mobile_key: "gth_demo_94f8a21c7e3b60d1",
    mobile_key_path: "~/.gotham/mobile.key",
    sleep_schedule: {
      typical_bedtime: "23:18",
      typical_wake_time: "06:58",
      avg_duration_minutes: 460,
      sample_count: 14,
      avg_breathing_bpm: 13.8,
    },
    today_nutrition: {
      calories_kcal: 1290,
      meal_count: 2,
      protein_g: 84,
      carbs_g: 118,
      fat_g: 49,
    },
    sleep_sessions: [
      {
        id: 1,
        started_at: sleep1Start,
        ended_at: sleep1End,
        duration_minutes: 465,
        mode: "audio_breathing",
        avg_breathing_bpm: 13.6,
        breathing_regularity: 0.94,
        pause_event_count: 0,
        disturbance_count: 1,
        notes: "Rested",
      },
      {
        id: 2,
        started_at: sleep2Start,
        ended_at: sleep2End,
        duration_minutes: 468,
        mode: "passive",
        avg_breathing_bpm: null,
        breathing_regularity: null,
        pause_event_count: 0,
        disturbance_count: 0,
        notes: "",
      },
      {
        id: 3,
        started_at: sleep3Start,
        ended_at: sleep3End,
        duration_minutes: 428,
        mode: "audio_breathing",
        avg_breathing_bpm: 14.1,
        breathing_regularity: 0.91,
        pause_event_count: 0,
        disturbance_count: 2,
        notes: "Late reading",
      },
    ],
    meals: [
      {
        id: 1,
        summary: "Seared salmon, quinoa & avocado bowl",
        note: "Post-morning block lunch",
        eaten_at: meal2Iso,
        status: "analyzed",
        provider: "gemini",
        calories_kcal: 740,
        protein_g: 52.0,
        carbs_g: 64.0,
        fat_g: 29.0,
        fiber_g: 11.0,
        items: [
          { name: "Atlantic salmon", portion: "180g" },
          { name: "Tri-color quinoa", portion: "1 cup" },
          { name: "Avocado & greens", portion: "half" },
        ],
      },
      {
        id: 2,
        summary: "Soft-boiled eggs, sourdough & Greek yogurt",
        note: "After morning run",
        eaten_at: meal1Iso,
        status: "analyzed",
        provider: "gemini",
        calories_kcal: 550,
        protein_g: 32.0,
        carbs_g: 54.0,
        fat_g: 20.0,
        fiber_g: 6.5,
        items: [
          { name: "Soft-boiled eggs", portion: "2 large" },
          { name: "Country sourdough", portion: "2 slices" },
          { name: "Greek yogurt & berries", portion: "150g" },
        ],
      },
    ],
  };

  return {
    planState,
    calendarState: {
      entries: calendarEntries,
      active_focus: {
        id: 1,
        title: "Prepare reconciliation question list for Atelier Nord call",
        project: "Essor",
        started: focusStarted,
      },
      browser_samples: browserSamples,
    },
    healthState,
  };
}

class CDPClient {
  private ws: WebSocket;
  private nextId = 1;
  private pending = new Map<number, { resolve: (v: any) => void; reject: (e: Error) => void }>();

  private constructor(ws: WebSocket) {
    this.ws = ws;
    ws.onmessage = (event) => {
      const msg = JSON.parse(String(event.data));
      if (msg.id && this.pending.has(msg.id)) {
        const p = this.pending.get(msg.id)!;
        this.pending.delete(msg.id);
        if (msg.error) p.reject(new Error(msg.error.message || JSON.stringify(msg.error)));
        else p.resolve(msg.result);
      }
    };
  }

  static async connect(wsUrl: string): Promise<CDPClient> {
    return new Promise((resolve, reject) => {
      const ws = new WebSocket(wsUrl);
      ws.onopen = () => resolve(new CDPClient(ws));
      ws.onerror = (e) => reject(new Error(`CDP WebSocket error: ${String(e)}`));
    });
  }

  send(method: string, params: Record<string, unknown> = {}): Promise<any> {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  close() {
    this.ws.close();
  }
}

async function wait(ms: number) {
  return new Promise((r) => setTimeout(r, ms));
}

async function capturePage(
  cdp: CDPClient,
  outPath: string,
  options: { width: number; height: number; dark: boolean; dpr?: number },
) {
  await cdp.send("Emulation.setDeviceMetricsOverride", {
    width: options.width,
    height: options.height,
    deviceScaleFactor: options.dpr ?? 2,
    mobile: options.width < 600,
  });
  await cdp.send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-color-scheme", value: options.dark ? "dark" : "light" }],
  });
  await wait(250);
  const { data } = await cdp.send("Page.captureScreenshot", {
    format: "png",
    fromSurface: true,
  });
  await Bun.write(outPath, Buffer.from(data, "base64"));
  console.log(`Captured ${outPath}`);
}

async function main() {
  await mkdir(OUT_DIR, { recursive: true });
  const demo = buildDemoState();

  const mealSvgs: Record<string, string> = {
    "1": makeMealSvg("Salmon & Quinoa", "#f3ede2", "#e07a5f", "#6a994e"),
    "2": makeMealSvg("Eggs & Sourdough", "#f5f1e8", "#d4a373", "#f4d35e"),
  };

  // Serve built Gotham web app with realistic seeded demo API
  const appServer = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(req) {
      const url = new URL(req.url);
      if (url.pathname === "/api/plan" && req.method === "POST") {
        return Response.json(demo.planState);
      }
      if (url.pathname === "/api/calendar" && req.method === "POST") {
        return Response.json(demo.calendarState);
      }
      if (url.pathname === "/api/health" && req.method === "POST") {
        return Response.json(demo.healthState);
      }
      if (url.pathname.startsWith("/api/meal-photo/")) {
        const id = url.pathname.split("/").pop() || "1";
        return new Response(mealSvgs[id] || mealSvgs["1"], {
          headers: { "Content-Type": "image/svg+xml" },
        });
      }
      const rel = url.pathname === "/" ? "index.html" : url.pathname.slice(1);
      const file = Bun.file(join(DIST_DIR, rel));
      if (await file.exists()) return new Response(file);
      return new Response("Not found", { status: 404 });
    },
  });

  // Serve built Journal PWA
  const journalServer = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(req) {
      const url = new URL(req.url);
      const rel = url.pathname === "/" ? "index.html" : url.pathname.slice(1);
      const file = Bun.file(join(JOURNAL_DIR, rel));
      if (await file.exists()) return new Response(file);
      return new Response("Not found", { status: 404 });
    },
  });

  const chromePath = findChrome();
  const debugPort = 9222 + Math.floor(Math.random() * 500);
  const chrome = Bun.spawn(
    [
      chromePath,
      "--headless=new",
      "--disable-gpu",
      "--no-first-run",
      "--no-default-browser-check",
      `--remote-debugging-port=${debugPort}`,
      "--window-size=1280,820",
      "about:blank",
    ],
    { stdout: "ignore", stderr: "ignore" },
  );

  try {
    // Wait for DevTools endpoint
    let wsUrl = "";
    for (let i = 0; i < 60; i++) {
      try {
        const targets = (await fetch(`http://127.0.0.1:${debugPort}/json/list`).then((r) =>
          r.json(),
        )) as Array<{ type: string; webSocketDebuggerUrl?: string }>;
        const page = targets.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
        if (page?.webSocketDebuggerUrl) {
          wsUrl = page.webSocketDebuggerUrl;
          break;
        }
      } catch {
        // retry
      }
      await wait(150);
    }
    if (!wsUrl) throw new Error("Failed to connect to Chrome DevTools");

    const cdp = await CDPClient.connect(wsUrl);
    await cdp.send("Page.enable");
    await cdp.send("Runtime.enable");

    const evalJs = async (expression: string) => {
      const res = await cdp.send("Runtime.evaluate", {
        expression,
        awaitPromise: true,
        returnByValue: true,
      });
      if (res.exceptionDetails) {
        throw new Error(res.exceptionDetails.text || "JS evaluation failed");
      }
      return res.result?.value;
    };

    // 1. Capture Gotham Desktop Web Views
    await cdp.send("Emulation.setDeviceMetricsOverride", {
      width: 1280,
      height: 800,
      deviceScaleFactor: 2,
      mobile: false,
    });
    await cdp.send("Page.navigate", { url: appServer.url.href });
    await wait(900);

    // Pin the sidebar open so the navigation rail is visible in desktop screenshots
    await evalJs(`
      (() => {
        const toggle = document.querySelector('#toggle');
        if (toggle && toggle.getAttribute('aria-expanded') !== 'true') toggle.click();
      })()
    `);
    await wait(300);

    const views: Array<{ id: string; name: string; after?: string }> = [
      { id: "now", name: "today" },
      {
        id: "calendar",
        name: "calendar",
        after: `
          const grid = document.querySelector('#cal-grid');
          if (grid) grid.scrollTop = 6.5 * 48;
        `,
      },
      { id: "projects", name: "projects" },
      { id: "health", name: "health" },
      { id: "review", name: "review" },
    ];

    for (const view of views) {
      await evalJs(`
        (() => {
          const btn = document.querySelector('gotham-navigation button[data-op="page"][data-id="${view.id}"]');
          if (btn) btn.click();
        })()
      `);
      await wait(550);
      if (view.after) {
        await evalJs(`(() => { ${view.after} })()`);
        await wait(250);
      }
      await capturePage(cdp, join(OUT_DIR, `${view.name}-light.png`), {
        width: 1280,
        height: 800,
        dark: false,
      });
      await capturePage(cdp, join(OUT_DIR, `${view.name}-dark.png`), {
        width: 1280,
        height: 800,
        dark: true,
      });
    }

    // 2. Capture Journal PWA (mobile viewport 390x844)
    await cdp.send("Emulation.setDeviceMetricsOverride", {
      width: 390,
      height: 844,
      deviceScaleFactor: 2,
      mobile: true,
    });
    await cdp.send("Page.navigate", { url: journalServer.url.href });
    await wait(700);

    // Seed realistic offline entries into IndexedDB and reload
    await evalJs(`
      (async () => {
        function makePhotoDataUrl(bg, accent, garnish) {
          const canvas = document.createElement('canvas');
          canvas.width = 240;
          canvas.height = 240;
          const ctx = canvas.getContext('2d');
          ctx.fillStyle = bg;
          ctx.fillRect(0, 0, 240, 240);
          ctx.fillStyle = '#faf9f6';
          ctx.beginPath();
          ctx.arc(120, 120, 82, 0, Math.PI * 2);
          ctx.fill();
          ctx.fillStyle = accent;
          ctx.beginPath();
          ctx.ellipse(106, 118, 42, 28, 0, 0, Math.PI * 2);
          ctx.fill();
          ctx.fillStyle = garnish;
          ctx.beginPath();
          ctx.arc(148, 134, 24, 0, Math.PI * 2);
          ctx.fill();
          return canvas.toDataURL('image/jpeg', 0.9);
        }

        const photo1 = makePhotoDataUrl('#f3ede2', '#e07a5f', '#6a994e');
        const photo2 = makePhotoDataUrl('#f5f1e8', '#d4a373', '#f4d35e');

        const now = new Date();
        const at = (h, m) =>
          new Date(now.getFullYear(), now.getMonth(), now.getDate(), h, m, 0, 0).getTime();

        const db = await new Promise((resolve, reject) => {
          const req = indexedDB.open('gotham-journal', 2);
          req.onupgradeneeded = (e) => {
            const store = e.oldVersion === 0
              ? req.result.createObjectStore('entries', { keyPath: 'id' })
              : req.transaction.objectStore('entries');
            if (!store.indexNames.contains('timeline')) {
              store.createIndex('timeline', ['start', 'id']);
            }
          };
          req.onsuccess = () => resolve(req.result);
          req.onerror = () => reject(req.error);
        });

        await new Promise((resolve, reject) => {
          const tx = db.transaction('entries', 'readwrite');
          const store = tx.objectStore('entries');
          store.clear();
          store.put({
            id: 'demo-meal-2',
            kind: 'Meal',
            note: 'Seared salmon, quinoa & avocado bowl',
            start: at(12, 42),
            end: null,
            photo: photo1,
            synced: true,
          });
          store.put({
            id: 'demo-act-1',
            kind: 'Activity',
            note: '5.4 km morning run along the river',
            start: at(7, 15),
            end: at(7, 50),
            photo: '',
            synced: false,
          });
          store.put({
            id: 'demo-meal-1',
            kind: 'Meal',
            note: 'Soft-boiled eggs, sourdough & berries',
            start: at(8, 5),
            end: null,
            photo: photo2,
            synced: true,
          });
          tx.oncomplete = () => resolve(true);
          tx.onerror = () => reject(tx.error);
        });
      })()
    `);
    await cdp.send("Page.reload");
    await wait(700);

    // Fill a subtle preview draft note so the form looks alive too
    await evalJs(`
      (() => {
        const note = document.getElementById('note');
        if (note) note.value = 'Matcha latte & roasted almonds';
      })()
    `);
    await wait(250);

    await capturePage(cdp, join(OUT_DIR, "journal-light.png"), {
      width: 390,
      height: 844,
      dark: false,
    });
    await capturePage(cdp, join(OUT_DIR, "journal-dark.png"), {
      width: 390,
      height: 844,
      dark: true,
    });

    cdp.close();
  } finally {
    chrome.kill();
    appServer.stop(true);
    journalServer.stop(true);
  }
}

await main();
