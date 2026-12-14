import { dayBounds, elapsed, type ActivityEvent } from "./activity";

export type CalendarCategory =
  | "focus"
  | "work"
  | "communication"
  | "browsing"
  | "personal"
  | "health"
  | "rest"
  | "sleep"
  | "unknown";

export const CATEGORIES: readonly {
  id: CalendarCategory;
  label: string;
  shortLabel: string;
}[] = [
  { id: "focus", label: "Focus", shortLabel: "Focus" },
  { id: "work", label: "Build & Work", shortLabel: "Work" },
  { id: "communication", label: "Communication", shortLabel: "Comms" },
  { id: "browsing", label: "Browsing", shortLabel: "Browsing" },
  { id: "personal", label: "Personal", shortLabel: "Personal" },
  { id: "health", label: "Health & Exercise", shortLabel: "Health" },
  { id: "rest", label: "Rest & Leisure", shortLabel: "Rest" },
  { id: "sleep", label: "Sleep", shortLabel: "Sleep" },
  { id: "unknown", label: "Unknown", shortLabel: "Unknown" },
];

export type CalendarEntry = {
  id: number;
  start_ts: number;
  end_ts: number;
  category: CalendarCategory;
  title: string;
  project: string | null;
  notes: string;
  source: "manual" | "focus" | "sleep_import";
  external_id: string | null;
};

export type BrowserSample = {
  minute: number;
  host: string;
};

export type ActiveFocus = {
  id: number;
  title: string;
  project: string;
  started: number;
};

export type BlockSource =
  | "manual"
  | "focus"
  | "sleep_import"
  | "live_focus"
  | "mac"
  | "browser"
  | "gap";

export type BlockDetail = {
  label: string;
  seconds: number;
};

export type CalendarBlock = {
  start: number;
  end: number;
  category: CalendarCategory;
  title: string;
  subtitle: string;
  project: string | null;
  notes: string;
  source: BlockSource;
  editable: boolean;
  entryId?: number;
  entryStartTs?: number;
  entryEndTs?: number;
  details: BlockDetail[];
};

export type DayRange = {
  day: number;
  until: number;
  date: Date;
  iso: string;
};

export type DayTimeline = DayRange & {
  blocks: CalendarBlock[];
  totalsByCategory: Record<CalendarCategory, number>;
  knownSeconds: number;
  unknownSeconds: number;
  sleepSeconds: number;
};

export type SleepImportRecord = {
  start_ts: number;
  end_ts: number;
  title: string;
  notes: string;
  external_id: string;
};

type Span = { start: number; end: number };

const WORK_APPS = [
  "code",
  "visual studio code",
  "cursor",
  "zed",
  "xcode",
  "ghostty",
  "terminal",
  "iterm",
  "iterm2",
  "warp",
  "alacritty",
  "kitty",
  "wezterm",
  "antigravity",
  "intellij",
  "webstorm",
  "pycharm",
  "rustrover",
  "goland",
  "linear",
  "figma",
  "notion",
  "obsidian",
  "notes",
  "pages",
  "numbers",
  "keynote",
  "excel",
  "word",
  "powerpoint",
  "tableplus",
  "postman",
  "insomnia",
  "docker",
  "gotham",
  "finder",
  "preview",
  "activity monitor",
  "system settings",
  "system preferences",
  "sublime text",
  "neovim",
  "vim",
  "claude",
  "chatgpt",
  "codex",
  "opencode",
];

const WORK_BUNDLES = [
  "com.microsoft.vscode",
  "com.todesktop.230313mzl4w4u92",
  "dev.zed.zed",
  "com.apple.dt.xcode",
  "com.mitchellh.ghostty",
  "com.apple.terminal",
  "com.googlecode.iterm2",
  "dev.warp.warp-stable",
  "org.alacritty",
  "net.kovidgoyal.kitty",
  "com.linear",
  "com.figma.desktop",
  "notion.id",
  "md.obsidian",
  "com.apple.notes",
  "com.apple.iwork.pages",
  "com.apple.iwork.numbers",
  "com.apple.iwork.keynote",
  "com.tinyapp.tableplus",
  "com.postmanlabs.mac",
  "com.docker.docker",
  "com.apple.finder",
  "com.apple.preview",
  "com.apple.activitymonitor",
  "com.apple.systempreferences",
  "com.jetbrains.",
  "com.gotham.",
];

const COMMS_APPS = [
  "mail",
  "messages",
  "slack",
  "discord",
  "zoom",
  "zoom.us",
  "microsoft teams",
  "teams",
  "facetime",
  "telegram",
  "whatsapp",
  "signal",
  "calendar",
  "spark",
  "mimestream",
  "superhuman",
  "thunderbird",
];

const COMMS_BUNDLES = [
  "com.apple.mail",
  "com.apple.mobilesms",
  "com.tinyspeck.slackmacgap",
  "com.hnc.discord",
  "us.zoom.xos",
  "com.microsoft.teams",
  "com.microsoft.teams2",
  "com.apple.facetime",
  "ru.keepcoder.telegram",
  "net.whatsapp.whatsapp",
  "org.whispersystems.signal-desktop",
  "com.apple.ical",
  "com.readdle.smartemail",
  "com.mimestream.mimestream",
  "com.superhuman.electron",
];

const BROWSER_APPS = [
  "google chrome",
  "chrome",
  "safari",
  "arc",
  "firefox",
  "brave browser",
  "brave",
  "microsoft edge",
  "edge",
  "dia",
  "orion",
  "zen",
  "zen browser",
  "comet",
  "chromium",
  "vivaldi",
  "opera",
];

const BROWSER_BUNDLES = [
  "com.google.chrome",
  "com.apple.safari",
  "company.thebrowser.browser",
  "org.mozilla.firefox",
  "com.brave.browser",
  "com.microsoft.edgemac",
  "com.kagi.kagimacos",
  "app.zen-browser.zen",
  "org.chromium.chromium",
  "com.vivaldi.vivaldi",
];

const REST_APPS = [
  "spotify",
  "music",
  "apple music",
  "tv",
  "apple tv",
  "netflix",
  "steam",
  "vlc",
  "iina",
  "photos",
  "podcasts",
  "books",
  "quicktime player",
];

const REST_BUNDLES = [
  "com.spotify.client",
  "com.apple.music",
  "com.apple.tv",
  "com.valvesoftware.steam",
  "org.videolan.vlc",
  "com.colliderli.iina",
  "com.apple.photos",
  "com.apple.podcasts",
  "com.apple.ibooksx",
];

const WORK_HOSTS = [
  "github.com",
  "gitlab.com",
  "linear.app",
  "figma.com",
  "notion.so",
  "docs.google.com",
  "sheets.google.com",
  "slides.google.com",
  "drive.google.com",
  "vercel.com",
  "cloudflare.com",
  "dash.cloudflare.com",
  "stackoverflow.com",
  "developer.mozilla.org",
  "crates.io",
  "docs.rs",
  "npmjs.com",
  "claude.ai",
  "chatgpt.com",
  "openai.com",
  "gemini.google.com",
  "localhost",
  "127.0.0.1",
];

const COMMS_HOSTS = [
  "mail.google.com",
  "calendar.google.com",
  "meet.google.com",
  "app.slack.com",
  "slack.com",
  "discord.com",
  "web.whatsapp.com",
  "web.telegram.org",
  "zoom.us",
  "outlook.live.com",
  "outlook.office.com",
  "teams.microsoft.com",
];

const REST_HOSTS = [
  "youtube.com",
  "youtu.be",
  "netflix.com",
  "twitch.tv",
  "spotify.com",
  "open.spotify.com",
  "x.com",
  "twitter.com",
  "reddit.com",
  "instagram.com",
  "tiktok.com",
  "news.ycombinator.com",
  "primevideo.com",
  "disneyplus.com",
  "hulu.com",
];

function matchesHost(host: string, list: string[]): boolean {
  return list.some((domain) => host === domain || host.endsWith("." + domain));
}

function matchesApp(
  appLower: string,
  bundleLower: string,
  apps: string[],
  bundles: string[],
): boolean {
  if (appLower && apps.includes(appLower)) return true;
  if (
    bundleLower &&
    bundles.some((b) =>
      b.endsWith(".") ? bundleLower.startsWith(b) : bundleLower === b,
    )
  ) {
    return true;
  }
  return false;
}

export function categorizeApp(app: string, bundle = ""): CalendarCategory {
  const a = app.trim().toLowerCase();
  const b = bundle.trim().toLowerCase();
  if (!a && !b) return "unknown";
  if (matchesApp(a, b, WORK_APPS, WORK_BUNDLES)) return "work";
  if (matchesApp(a, b, COMMS_APPS, COMMS_BUNDLES)) return "communication";
  if (matchesApp(a, b, BROWSER_APPS, BROWSER_BUNDLES)) return "browsing";
  if (matchesApp(a, b, REST_APPS, REST_BUNDLES)) return "rest";
  return "unknown";
}

export function categorizeHost(host: string): CalendarCategory {
  const normalized = host.trim().toLowerCase().replace(/\.$/, "");
  if (!normalized) return "unknown";
  if (matchesHost(normalized, WORK_HOSTS)) return "work";
  if (matchesHost(normalized, COMMS_HOSTS)) return "communication";
  if (matchesHost(normalized, REST_HOSTS)) return "rest";
  return "browsing";
}

function localIso(date: Date): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, "0");
  const d = String(date.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

export function dayOffsetFromToday(targetDate: Date, now = new Date()): number {
  const targetUtc = Date.UTC(
    targetDate.getFullYear(),
    targetDate.getMonth(),
    targetDate.getDate(),
  );
  const nowUtc = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  return Math.round((targetUtc - nowUtc) / 86400000);
}

export function rangeDays(
  mode: "day" | "week",
  offset: number,
  now = new Date(),
): { start: number; end: number; days: DayRange[] } {
  const days: DayRange[] = [];
  if (mode === "day") {
    const bounds = dayBounds(offset, now);
    const date = new Date(bounds.day * 1000);
    days.push({ ...bounds, date, iso: localIso(date) });
    return { start: bounds.day, end: bounds.until, days };
  }
  const today = new Date(now);
  today.setHours(0, 0, 0, 0);
  const mondayShift = -((today.getDay() + 6) % 7) + offset * 7;
  for (let i = 0; i < 7; i++) {
    const bounds = dayBounds(mondayShift + i, today);
    const date = new Date(bounds.day * 1000);
    days.push({ ...bounds, date, iso: localIso(date) });
  }
  return { start: days[0].day, end: days[6].until, days };
}

export function toLocalDateTimeInput(ts: number): string {
  const d = new Date(ts * 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function fromLocalDateTimeInput(value: string): number | null {
  if (!value) return null;
  const ms = new Date(value).getTime();
  if (!Number.isFinite(ms)) return null;
  return Math.floor(ms / 1000);
}

export function formatClock(ts: number): string {
  const d = new Date(ts * 1000);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

export function formatRange(start: number, end: number): string {
  return `${formatClock(start)} - ${formatClock(end)}`;
}

function parseTimestamp(raw: unknown): number | null {
  if (typeof raw === "number" && Number.isFinite(raw)) {
    return raw > 1e12 ? Math.round(raw / 1000) : Math.round(raw);
  }
  if (typeof raw === "string") {
    const trimmed = raw.trim();
    if (!trimmed) return null;
    if (/^\d+(\.\d+)?$/.test(trimmed)) {
      const n = Number(trimmed);
      return n > 1e12 ? Math.round(n / 1000) : Math.round(n);
    }
    const ms = Date.parse(trimmed);
    if (Number.isFinite(ms)) return Math.round(ms / 1000);
  }
  return null;
}

export function parseSleepImport(raw: string): SleepImportRecord[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    throw new Error("Expected valid JSON sleep data.");
  }
  const obj =
    parsed && typeof parsed === "object" && !Array.isArray(parsed)
      ? (parsed as Record<string, unknown>)
      : null;
  const list = Array.isArray(parsed)
    ? parsed
    : obj && Array.isArray(obj.items)
      ? obj.items
      : obj && Array.isArray(obj.sleep)
        ? obj.sleep
        : obj && Array.isArray(obj.records)
          ? obj.records
          : null;
  if (!list) {
    throw new Error(
      "Expected a JSON array or an object with items, sleep, or records.",
    );
  }
  if (!list.length) {
    throw new Error("No sleep intervals found in JSON.");
  }
  return list.map((item, idx) => {
    if (!item || typeof item !== "object") {
      throw new Error(`Sleep record #${idx + 1} is not an object.`);
    }
    const rec = item as Record<string, unknown>;
    const start_ts = parseTimestamp(
      rec.start ?? rec.start_ts ?? rec.startTime ?? rec.bedtime_start ?? rec.from,
    );
    const end_ts = parseTimestamp(
      rec.end ?? rec.end_ts ?? rec.endTime ?? rec.bedtime_end ?? rec.to,
    );
    if (start_ts === null || end_ts === null) {
      throw new Error(`Sleep record #${idx + 1} is missing start or end time.`);
    }
    if (end_ts <= start_ts) {
      throw new Error(`Sleep record #${idx + 1} ends before it starts.`);
    }
    if (end_ts - start_ts > 48 * 3600) {
      throw new Error(`Sleep record #${idx + 1} exceeds 48 hours.`);
    }
    const rawId = rec.id ?? rec.external_id;
    const external_id =
      rawId !== undefined && rawId !== null && String(rawId).trim()
        ? `sleep/${String(rawId).trim()}`
        : `sleep/${start_ts}-${end_ts}`;
    const title =
      typeof rec.title === "string" && rec.title.trim()
        ? rec.title.trim().slice(0, 300)
        : "Sleep";
    const noteParts = [
      typeof rec.stage === "string" && rec.stage.trim()
        ? `Stage: ${rec.stage.trim()}`
        : "",
      typeof rec.source === "string" && rec.source.trim()
        ? `Source: ${rec.source.trim()}`
        : "",
      typeof rec.notes === "string" ? rec.notes.trim() : "",
    ].filter(Boolean);
    return {
      start_ts,
      end_ts,
      title,
      notes: noteParts.join(" · ").slice(0, 12000),
      external_id: external_id.slice(0, 300),
    };
  });
}

function mergeSpans(spans: Span[]): Span[] {
  if (!spans.length) return [];
  const sorted = [...spans].sort((a, b) => a.start - b.start || a.end - b.end);
  const out: Span[] = [{ ...sorted[0] }];
  for (let i = 1; i < sorted.length; i++) {
    const prev = out[out.length - 1];
    const curr = sorted[i];
    if (curr.start <= prev.end) {
      prev.end = Math.max(prev.end, curr.end);
    } else {
      out.push({ ...curr });
    }
  }
  return out;
}

function subtractSpans(span: Span, occupied: Span[]): Span[] {
  let cursor = span.start;
  const result: Span[] = [];
  for (const occ of occupied) {
    if (occ.end <= cursor) continue;
    if (occ.start >= span.end) break;
    if (occ.start > cursor) {
      result.push({ start: cursor, end: Math.min(span.end, occ.start) });
    }
    cursor = Math.max(cursor, occ.end);
    if (cursor >= span.end) break;
  }
  if (cursor < span.end) {
    result.push({ start: cursor, end: span.end });
  }
  return result;
}

function hasOverlap(aStart: number, aEnd: number, spans: Span[]): boolean {
  return spans.some((s) => s.end > aStart && s.start < aEnd);
}

function mergeDetails(a: BlockDetail[], b: BlockDetail[]): BlockDetail[] {
  const map = new Map<string, number>();
  for (const item of [...a, ...b]) {
    map.set(item.label, (map.get(item.label) ?? 0) + item.seconds);
  }
  return [...map]
    .map(([label, seconds]) => ({ label, seconds }))
    .sort((x, y) => y.seconds - x.seconds || x.label.localeCompare(y.label));
}

function summarizeDetails(details: BlockDetail[]): {
  title: string;
  subtitle: string;
} {
  if (!details.length) return { title: "Activity", subtitle: "" };
  const top = details[0];
  const title =
    details.length === 1 ? top.label : `${top.label} +${details.length - 1}`;
  const subtitle = details
    .slice(0, 4)
    .map((d) => `${d.label} ${elapsed(d.seconds)}`)
    .join(" · ");
  return { title, subtitle };
}

function coalesceAutoBlocks(
  blocks: CalendarBlock[],
  higherOccupied: Span[],
): CalendarBlock[] {
  if (!blocks.length) return [];
  const sorted = [...blocks].sort((a, b) => a.start - b.start || a.end - b.end);
  const out: CalendarBlock[] = [];
  for (const block of sorted) {
    const prev = out[out.length - 1];
    if (
      prev &&
      prev.category === block.category &&
      prev.source === block.source &&
      block.start - prev.end <= 60 &&
      block.start >= prev.end &&
      !hasOverlap(prev.end, block.start, higherOccupied)
    ) {
      prev.end = block.end;
      prev.details = mergeDetails(prev.details, block.details);
      const summary = summarizeDetails(prev.details);
      prev.title =
        prev.category === "unknown"
          ? "Unknown"
          : summary.title;
      prev.subtitle =
        prev.category === "unknown"
          ? `${summary.subtitle} · Click to classify`
          : summary.subtitle;
    } else {
      out.push({ ...block, details: [...block.details] });
    }
  }
  return out;
}

function gapSubtitle(
  start: number,
  end: number,
  macEvents: ActivityEvent[],
): string {
  let latestPower: "sleep" | "wake" | null = null;
  let latestPowerAt = -Infinity;
  for (const ev of macEvents) {
    if (
      (ev.kind === "sleep" || ev.kind === "wake") &&
      ev.start <= start + 60 &&
      ev.start > latestPowerAt
    ) {
      latestPowerAt = ev.start;
      latestPower = ev.kind;
    }
  }
  if (
    latestPower === "sleep" ||
    macEvents.some(
      (ev) => ev.kind === "sleep" && ev.start >= start && ev.start < end,
    )
  ) {
    return "Mac asleep · Click to log";
  }
  const overlapping = macEvents.filter(
    (ev) => ev.end > start && ev.start < end && ev.kind !== "active",
  );
  if (overlapping.some((ev) => ev.kind === "locked")) {
    return "Locked or display off · Click to log";
  }
  if (overlapping.some((ev) => ev.kind === "idle")) {
    return "Idle · Click to log";
  }
  if (overlapping.some((ev) => ev.kind === "excluded")) {
    return "Excluded app · Click to log";
  }
  return "No activity logged · Click to log";
}

export function emptyCategoryTotals(): Record<CalendarCategory, number> {
  return {
    focus: 0,
    work: 0,
    communication: 0,
    browsing: 0,
    personal: 0,
    health: 0,
    rest: 0,
    sleep: 0,
    unknown: 0,
  };
}

export function buildDayTimeline(input: {
  day: number;
  until: number;
  nowSec: number;
  entries: CalendarEntry[];
  activeFocus: ActiveFocus | null;
  macEvents: ActivityEvent[];
  browserSamples: BrowserSample[];
}): DayTimeline {
  const {
    day,
    until,
    nowSec,
    entries,
    activeFocus,
    macEvents,
    browserSamples,
  } = input;
  const accountedEnd = Math.min(until, nowSec);
  let occupied: Span[] = [];
  const blocks: CalendarBlock[] = [];

  // Layer 1: manual & sleep_import entries (latest created wins overlaps)
  const manualEntries = entries
    .filter((e) => e.source === "manual" || e.source === "sleep_import")
    .sort((a, b) => b.id - a.id);

  for (const entry of manualEntries) {
    const s = Math.max(day, entry.start_ts);
    const e = Math.min(until, entry.end_ts);
    if (e <= s) continue;
    for (const part of subtractSpans({ start: s, end: e }, occupied)) {
      blocks.push({
        start: part.start,
        end: part.end,
        category: entry.category,
        title: entry.title,
        subtitle: entry.project || (entry.source === "sleep_import" ? "Imported sleep" : ""),
        project: entry.project,
        notes: entry.notes,
        source: entry.source,
        editable: true,
        entryId: entry.id,
        entryStartTs: entry.start_ts,
        entryEndTs: entry.end_ts,
        details: [{ label: entry.title, seconds: part.end - part.start }],
      });
      occupied = mergeSpans([...occupied, part]);
    }
  }

  // Layer 2: logged focus sessions + active live focus
  const focusEntries = entries
    .filter((e) => e.source === "focus")
    .sort((a, b) => b.id - a.id);

  for (const entry of focusEntries) {
    const s = Math.max(day, entry.start_ts);
    const e = Math.min(until, entry.end_ts);
    if (e <= s) continue;
    for (const part of subtractSpans({ start: s, end: e }, occupied)) {
      blocks.push({
        start: part.start,
        end: part.end,
        category: entry.category,
        title: entry.title,
        subtitle: entry.project || "Focus session",
        project: entry.project,
        notes: entry.notes,
        source: "focus",
        editable: true,
        entryId: entry.id,
        entryStartTs: entry.start_ts,
        entryEndTs: entry.end_ts,
        details: [{ label: entry.title, seconds: part.end - part.start }],
      });
      occupied = mergeSpans([...occupied, part]);
    }
  }

  if (activeFocus && nowSec > activeFocus.started) {
    const s = Math.max(day, activeFocus.started);
    const e = Math.min(until, nowSec);
    if (e > s) {
      for (const part of subtractSpans({ start: s, end: e }, occupied)) {
        blocks.push({
          start: part.start,
          end: part.end,
          category: "focus",
          title: activeFocus.title,
          subtitle: `${activeFocus.project} · In focus`,
          project: activeFocus.project,
          notes: "",
          source: "live_focus",
          editable: false,
          details: [{ label: activeFocus.title, seconds: part.end - part.start }],
        });
        occupied = mergeSpans([...occupied, part]);
      }
    }
  }

  const preAutoOccupied = [...occupied];

  // Index browser samples by minute for quick lookup
  const samplesByMinute = new Map<number, string>();
  for (const sample of browserSamples) {
    samplesByMinute.set(sample.minute, sample.host);
  }

  // Layer 3: Mac active events (refined with browser samples when browsing)
  const macRaw: CalendarBlock[] = [];
  const activeMac = macEvents
    .filter((ev) => ev.kind === "active" && ev.end > ev.start)
    .sort((a, b) => a.start - b.start);

  for (const ev of activeMac) {
    const s = Math.max(day, ev.start);
    const e = Math.min(until, ev.end);
    if (e <= s) continue;
    const baseCategory = categorizeApp(ev.app, ev.bundle ?? "");
    const appLabel = ev.app || "Unknown app";
    for (const part of subtractSpans({ start: s, end: e }, occupied)) {
      if (baseCategory !== "browsing") {
        const secs = part.end - part.start;
        macRaw.push({
          start: part.start,
          end: part.end,
          category: baseCategory,
          title: baseCategory === "unknown" ? "Unknown" : appLabel,
          subtitle:
            baseCategory === "unknown"
              ? `${appLabel} · Click to classify`
              : appLabel,
          project: null,
          notes: "",
          source: "mac",
          editable: false,
          details: [{ label: appLabel, seconds: secs }],
        });
        occupied = mergeSpans([...occupied, part]);
        continue;
      }

      // Split browser foreground interval by minute-level browser host samples when available
      let cursor = part.start;
      while (cursor < part.end) {
        const min = Math.floor(cursor / 60);
        const sliceEnd = Math.min(part.end, (min + 1) * 60);
        const host = samplesByMinute.get(min);
        const cat = host ? categorizeHost(host) : "browsing";
        const label = host || appLabel;
        macRaw.push({
          start: cursor,
          end: sliceEnd,
          category: cat,
          title: label,
          subtitle: host ? `${appLabel} · ${host}` : appLabel,
          project: null,
          notes: "",
          source: "mac",
          editable: false,
          details: [{ label, seconds: sliceEnd - cursor }],
        });
        occupied = mergeSpans([...occupied, { start: cursor, end: sliceEnd }]);
        cursor = sliceEnd;
      }
    }
  }

  const macBlocks = coalesceAutoBlocks(macRaw, preAutoOccupied);
  occupied = mergeSpans([
    ...occupied,
    ...macBlocks.map((b) => ({ start: b.start, end: b.end })),
  ]);
  blocks.push(...macBlocks);

  // Layer 4: Remaining browser samples not covered by Mac activity or higher layers
  const preBrowserOccupied = [...occupied];
  const browserRaw: CalendarBlock[] = [];
  const sortedSamples = [...browserSamples].sort((a, b) => a.minute - b.minute);
  for (const sample of sortedSamples) {
    const s = Math.max(day, sample.minute * 60);
    const e = Math.min(accountedEnd, (sample.minute + 1) * 60);
    if (e <= s) continue;
    const cat = categorizeHost(sample.host);
    for (const part of subtractSpans({ start: s, end: e }, occupied)) {
      browserRaw.push({
        start: part.start,
        end: part.end,
        category: cat,
        title: sample.host,
        subtitle: sample.host,
        project: null,
        notes: "",
        source: "browser",
        editable: false,
        details: [{ label: sample.host, seconds: part.end - part.start }],
      });
      occupied = mergeSpans([...occupied, part]);
    }
  }

  const browserBlocks = coalesceAutoBlocks(browserRaw, preBrowserOccupied);
  occupied = mergeSpans([
    ...occupied,
    ...browserBlocks.map((b) => ({ start: b.start, end: b.end })),
  ]);
  blocks.push(...browserBlocks);

  // Layer 5: Unknown gap filler for all unaccounted elapsed time
  if (accountedEnd > day) {
    const gaps = subtractSpans({ start: day, end: accountedEnd }, occupied);
    for (const gap of gaps) {
      const secs = gap.end - gap.start;
      blocks.push({
        start: gap.start,
        end: gap.end,
        category: "unknown",
        title: "Unknown",
        subtitle: gapSubtitle(gap.start, gap.end, macEvents),
        project: null,
        notes: "",
        source: "gap",
        editable: false,
        details: [{ label: "Unlogged time", seconds: secs }],
      });
    }
  }

  blocks.sort((a, b) => a.start - b.start || a.end - b.end);

  const totalsByCategory = emptyCategoryTotals();
  for (const block of blocks) {
    totalsByCategory[block.category] += block.end - block.start;
  }
  const unknownSeconds = totalsByCategory.unknown;
  const sleepSeconds = totalsByCategory.sleep;
  const knownSeconds = Object.entries(totalsByCategory).reduce(
    (sum, [cat, secs]) => (cat === "unknown" ? sum : sum + secs),
    0,
  );

  const date = new Date(day * 1000);
  return {
    day,
    until,
    date,
    iso: localIso(date),
    blocks,
    totalsByCategory,
    knownSeconds,
    unknownSeconds,
    sleepSeconds,
  };
}
