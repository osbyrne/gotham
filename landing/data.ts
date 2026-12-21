import { Schema } from "effect";

export const ScreenId = Schema.Literals([
  "today",
  "calendar",
  "projects",
  "health",
  "review",
  "journal",
]);
export type ScreenId = typeof ScreenId.Type;

export const ThemeMode = Schema.Literals(["light", "dark"]);
export type ThemeMode = typeof ThemeMode.Type;

export interface AppScreen {
  readonly id: ScreenId;
  readonly label: string;
  readonly glyph: string;
  readonly eyebrow: string;
  readonly headline: string;
  readonly summary: string;
  readonly bullets: ReadonlyArray<string>;
  readonly lightSrc: string;
  readonly darkSrc: string;
  readonly alt: string;
  readonly device: "desktop" | "mobile";
  readonly accentKey: "focus" | "work" | "comms" | "health" | "sleep" | "browsing";
}

export const APP_SCREENS: ReadonlyArray<AppScreen> = [
  {
    id: "today",
    label: "Today",
    glyph: "calendar-clock",
    eyebrow: "Single recommendation",
    headline: "One next action or decision, with the reason in plain sight.",
    summary:
      "Tell Gotham how much time you have: 15 min, 30 min, 60 min, or flexible. It keeps an active focus first, prioritizes due and urgent commitments, lifts stalled projects, and lets you ask why any item is at the top.",
    bullets: [
      "Live focus timer that logs straight into your daily timeline when paused or finished",
      "Explicit ranking rationale via “Why this task?” plus one-tap helpfulness rating",
      "Defer to tomorrow or capture a decision and its reasoning at completion",
    ],
    lightSrc: "/screenshots/today-light.png",
    darkSrc: "/screenshots/today-dark.png",
    alt: "Gotham Today view showing an active focus task for Essor, ranked queue, and available time check-in",
    device: "desktop",
    accentKey: "focus",
  },
  {
    id: "calendar",
    label: "Calendar",
    glyph: "calendar-days",
    eyebrow: "24-hour timeline",
    headline: "See where the day actually went, and close every unknown gap.",
    summary:
      "Daily and weekly timelines merge Gotham focus sessions, Chrome hostname samples, optional Mac desktop capture, manual logs, and sleep intervals into one color-coded view.",
    bullets: [
      "Category totals for Focus, Work, Comms, Browsing, Personal, Health, Rest, and Sleep",
      "Unaccounted elapsed time surfaces as Unknown and can be logged in one click",
      "Overnight sleep clips cleanly across midnight and supports JSON import or Android sync",
    ],
    lightSrc: "/screenshots/calendar-light.png",
    darkSrc: "/screenshots/calendar-dark.png",
    alt: "Gotham Calendar view showing color-coded 24-hour blocks for Sleep, Health, Focus, Communication, and Work",
    device: "desktop",
    accentKey: "work",
  },
  {
    id: "projects",
    label: "Projects",
    glyph: "folders",
    eyebrow: "Verified weekly outcomes",
    headline: "Checking boxes does not count as progress. Evidence does.",
    summary:
      "Each active project carries one observable Monday to Sunday outcome. Marking a project advanced or reached requires written evidence, while paused projects step aside cleanly without losing history.",
    bullets: [
      "Weekly outcomes per project alongside open task counts and quick task entry",
      "Stalled projects automatically receive a boost in Today's ranking queue",
      "Distinguishes busy activity across repos from real movement toward an outcome",
    ],
    lightSrc: "/screenshots/projects-light.png",
    darkSrc: "/screenshots/projects-dark.png",
    alt: "Gotham Projects view showing weekly outcomes, progress states, and evidence across five projects",
    device: "desktop",
    accentKey: "comms",
  },
  {
    id: "health",
    label: "Health",
    glyph: "moon",
    eyebrow: "Sleep & meals",
    headline: "Local sleep patterns, meal photos, and private LAN pairing.",
    summary:
      "Track passive overnight sleep estimates, optional on-device breathing sessions, and meal photos with configurable vision nutrition estimates, synced directly from your phone over Wi-Fi.",
    bullets: [
      "QR code pairing authenticates with your local ~/.gotham/mobile.key on LAN",
      "Configurable vision provider (Gemini, OpenAI, Ollama, or none) for meal macros",
      "Keeps personal capacity signals separate from work output",
    ],
    lightSrc: "/screenshots/health-light.png",
    darkSrc: "/screenshots/health-dark.png",
    alt: "Gotham Health view showing estimated bedtime and wake time, nutrition summary, breathing metrics, and Android QR pairing",
    device: "desktop",
    accentKey: "health",
  },
  {
    id: "review",
    label: "Review",
    glyph: "chart-no-axes-column",
    eyebrow: "Explicit learning loop",
    headline: "Track whether the manager is actually helping, with transparent rules.",
    summary:
      "Review separates advice quality from project progress. Rate recommendations lightly; when the same friction is reported on two separate days in a week, Gotham proposes one concrete adjustment to try.",
    bullets: [
      "Zero black-box self-rewriting objectives or uninvited notification spam",
      "Weekly view of completed tasks, moving outcomes, and helpful vs. unhelpful advice",
      "Full history stays inspectable in ordinary local SQLite tables",
    ],
    lightSrc: "/screenshots/review-light.png",
    darkSrc: "/screenshots/review-dark.png",
    alt: "Gotham Weekly Review showing tasks completed, projects moving, helpful advice ratio, and a proposed timing adjustment",
    device: "desktop",
    accentKey: "browsing",
  },
  {
    id: "journal",
    label: "Journal PWA",
    glyph: "smartphone",
    eyebrow: "Offline mobile capture",
    headline: "Log meals, activities, and sleep offline; sync when back on Wi-Fi.",
    summary:
      "Built with Effect UI, StyleX, and IndexedDB. Capture resized meal photos and start or stop manual activity and sleep timers even in airplane mode, then upload to your local Gotham server.",
    bullets: [
      "Works disconnected after first load; supports JSON backup and restore",
      "No background sensing, no cloud account, and upload-only sync to your LAN port",
      "Installable on Android over USB or private HTTPS reverse proxy",
    ],
    lightSrc: "/screenshots/journal-light.png",
    darkSrc: "/screenshots/journal-dark.png",
    alt: "Gotham offline Journal PWA on mobile showing Meal, Activity, and Sleep tabs with photo history",
    device: "mobile",
    accentKey: "sleep",
  },
];

export const DESKTOP_SCREENS = APP_SCREENS.filter((s) => s.device === "desktop");

export interface SimulatorTask {
  readonly id: string;
  readonly title: string;
  readonly project: string;
  readonly minutes: number;
  readonly dueToday: boolean;
  readonly priority: boolean;
  readonly decision: boolean;
  readonly personalInput: boolean;
  readonly stalledProject: boolean;
  readonly daysSinceLastDone: number;
  readonly note: string;
}

export const SIMULATOR_TASKS: ReadonlyArray<SimulatorTask> = [
  {
    id: "t-essor",
    title: "Prepare reconciliation question list for Atelier Nord call",
    project: "Essor",
    minutes: 30,
    dueToday: true,
    priority: true,
    decision: false,
    personalInput: true,
    stalledProject: false,
    daysSinceLastDone: 1,
    note: "Focus on the last time a wire transfer failed to match an order.",
  },
  {
    id: "t-helion-decision",
    title: "Decide whether Helion targets WarpX 25.04 or custom solver first",
    project: "Helion",
    minutes: 20,
    dueToday: false,
    priority: true,
    decision: true,
    personalInput: true,
    stalledProject: true,
    daysSinceLastDone: 5,
    note: "Unblocks stalled project Helion and sets the benchmark scope for the week.",
  },
  {
    id: "t-helion-sample",
    title: "Ask an engineer for a sample WarpX workload",
    project: "Helion",
    minutes: 15,
    dueToday: false,
    priority: false,
    decision: false,
    personalInput: true,
    stalledProject: true,
    daysSinceLastDone: 5,
    note: "Quick 15-minute outreach to unblock reference inputs.",
  },
  {
    id: "t-wikigems",
    title: "Confirm invoice retry alert threshold with ops",
    project: "WikiGems",
    minutes: 15,
    dueToday: false,
    priority: false,
    decision: false,
    personalInput: true,
    stalledProject: false,
    daysSinceLastDone: 0,
    note: "Captured from Chrome extension; short operational follow-up.",
  },
  {
    id: "t-utxowear",
    title: "Sketch two openings for heavyweight tee ad",
    project: "UTXOwear",
    minutes: 45,
    dueToday: false,
    priority: false,
    decision: false,
    personalInput: false,
    stalledProject: false,
    daysSinceLastDone: 3,
    note: "Starter suggestion; compares how quickly the print reads in two frames.",
  },
];

export interface RankedTask {
  readonly task: SimulatorTask;
  readonly fitsCapacity: boolean;
  readonly active: boolean;
  readonly reason: string;
}

/**
 * Mirrors Gotham's deterministic queue ordering in src/queue.sql:
 * 1. Active focus stays first
 * 2. Due today & priority outrank time fit
 * 3. Fits available time window (when set)
 * 4. Personal inputs precede starter suggestions
 * 5. Stalled projects get a boost
 * 6. Less recently completed projects win ties
 */
export function rankQueue(options: {
  readonly capacity: number | null;
  readonly activeId: string | null;
  readonly deferredIds: ReadonlyArray<string>;
  readonly helionStalled: boolean;
}): ReadonlyArray<RankedTask> {
  const { capacity, activeId, deferredIds, helionStalled } = options;
  const deferred = new Set(deferredIds);

  const visible = SIMULATOR_TASKS.filter((t) => !deferred.has(t.id)).map((t) =>
    t.project === "Helion" ? { ...t, stalledProject: helionStalled } : t,
  );

  const score = (t: SimulatorTask) => {
    const isActive = t.id === activeId ? 1 : 0;
    const isDue = t.dueToday ? 1 : 0;
    const isPrio = t.priority ? 1 : 0;
    const fits = capacity === null || t.minutes <= capacity ? 1 : 0;
    const personal = t.personalInput ? 1 : 0;
    const stalled = t.stalledProject ? 1 : 0;
    return [isActive, isDue, isPrio, fits, personal, stalled, t.daysSinceLastDone, -t.minutes];
  };

  const sorted = [...visible].sort((a, b) => {
    const sa = score(a);
    const sb = score(b);
    for (let i = 0; i < sa.length; i++) {
      if (sa[i] !== sb[i]) return sb[i]! - sa[i]!;
    }
    return a.id.localeCompare(b.id);
  });

  return sorted.map((task) => {
    const active = task.id === activeId;
    const fitsCapacity = capacity === null || task.minutes <= capacity;
    const reasons: string[] = [];
    if (active) reasons.push("Active focus stays first");
    if (task.dueToday) reasons.push("due today");
    if (task.priority) reasons.push("marked priority");
    if (capacity !== null) {
      reasons.push(
        fitsCapacity ? `fits your ${capacity} min window` : `exceeds ${capacity} min window`,
      );
    }
    if (task.stalledProject) reasons.push(`boosted because ${task.project} is stalled`);
    if (!task.personalInput) reasons.push("starter suggestion");
    const raw = reasons.join(" · ");
    const reason = raw
      ? raw.charAt(0).toUpperCase() + raw.slice(1) + "."
      : "Next best fit in your queue.";
    return { task, fitsCapacity, active, reason };
  });
}

export interface SurfaceItem {
  readonly name: string;
  readonly stack: string;
  readonly glyph: string;
  readonly description: string;
  readonly detail: string;
}

export const SURFACES: ReadonlyArray<SurfaceItem> = [
  {
    name: "macOS Desktop App",
    stack: "Tauri · Rust · Control Center",
    glyph: "monitor",
    description:
      "Native menu bar hourglass, optional foreground activity recorder in owner-only SQLite, and macOS Control Center widget.",
    detail: "No screenshots, keystrokes, or clipboard capture.",
  },
  {
    name: "Local Web Workspace",
    stack: "Axum · Effect UI · StyleX",
    glyph: "calendar-clock",
    description:
      "Binds strictly to 127.0.0.1 with an ordinary SQLite database in ~/.gotham/gotham.sqlite. Fast, inspectable, and login-free.",
    detail: "Shared navigation and toolbar rendered with Effect UI + StyleX.",
  },
  {
    name: "Chrome Extension",
    stack: "WXT · WebAuthn Passkey",
    glyph: "focus",
    description:
      "Pairs locally with Touch ID, shows your next action in the popup, saves stripped page drafts, and optionally samples active hostnames.",
    detail: "Skips incognito, localhost, IPs, and excluded domains.",
  },
  {
    name: "Offline Journal PWA",
    stack: "Bun · Effect UI · StyleX · IndexedDB",
    glyph: "utensils",
    description:
      "Airplane-mode meal photo capture plus manual activity and sleep timers that sync upload-only to your local Gotham LAN endpoint.",
    detail: "JSON backup and restore included, with no cloud account.",
  },
  {
    name: "Android App",
    stack: "NitroUI · Kotlin Native Modules",
    glyph: "smartphone",
    description:
      "Passive overnight sleep schedule estimation, opt-in on-device breathing listening, meal photo queue, and QR code LAN pairing.",
    detail: "Audio processed strictly in memory; never leaves the device.",
  },
  {
    name: "Local Context Library",
    stack: "Git · GitHub CLI · Agent Metadata",
    glyph: "library-big",
    description:
      "Reads local Git branches plus Codex, T3 Code, OpenCode, and Claude Code titles and paths so you can turn real work into tasks.",
    detail: "Reads metadata only, with no transcript scraping.",
  },
];

export interface CommandSnippet {
  readonly id: string;
  readonly label: string;
  readonly note: string;
  readonly command: string;
}

export const QUICKSTART_COMMANDS: ReadonlyArray<CommandSnippet> = [
  {
    id: "install",
    label: "Install dependencies",
    note: "Lockfile-pinned install with Bun",
    command: "bun install --frozen-lockfile",
  },
  {
    id: "desktop",
    label: "Run macOS desktop prototype",
    note: "Tauri + Vite live reload against ~/.gotham/gotham.sqlite",
    command: "bun run dev",
  },
  {
    id: "web",
    label: "Run local loopback web server",
    note: "Builds web frontend and starts Axum at http://127.0.0.1:4781",
    command: "bun run start",
  },
  {
    id: "pwa",
    label: "Run offline Journal PWA",
    note: "Builds with Effect UI + StyleX and serves via Bun on port 4178",
    command: "bun run pwa",
  },
];
