import { expect, test } from "bun:test";
import { dayBounds } from "./activity";
import {
  buildDayTimeline,
  categorizeApp,
  categorizeHost,
  fromLocalDateTimeInput,
  parseSleepImport,
  rangeDays,
  toLocalDateTimeInput,
} from "./calendar";

test("rangeDays computes day and Monday-Sunday week bounds", () => {
  // Wednesday, Dec 16, 2026
  const wed = new Date(2026, 11, 16, 15, 30, 0);
  const day = rangeDays("day", 0, wed);
  expect(day.days).toHaveLength(1);
  expect(day.days[0].iso).toBe("2026-12-16");

  const week = rangeDays("week", 0, wed);
  expect(week.days).toHaveLength(7);
  expect(week.days[0].iso).toBe("2026-12-14");
  expect(week.days[6].iso).toBe("2026-12-20");
  expect(week.start).toBe(week.days[0].day);
  expect(week.end).toBe(week.days[6].until);

  const prevWeek = rangeDays("week", -1, wed);
  expect(prevWeek.days[0].iso).toBe("2026-12-07");
  expect(prevWeek.end).toBe(week.start);
});

test("categorizeApp and categorizeHost map known tools and mark unrecognized apps unknown", () => {
  expect(categorizeApp("Cursor")).toBe("work");
  expect(categorizeApp("CustomEditor", "com.microsoft.VSCode")).toBe("work");
  expect(categorizeApp("Slack")).toBe("communication");
  expect(categorizeApp("Google Chrome")).toBe("browsing");
  expect(categorizeApp("Spotify")).toBe("rest");
  expect(categorizeApp("SomeMysteryApp")).toBe("unknown");

  expect(categorizeHost("github.com")).toBe("work");
  expect(categorizeHost("mail.google.com")).toBe("communication");
  expect(categorizeHost("youtube.com")).toBe("rest");
  expect(categorizeHost("example.org")).toBe("browsing");
});

test("past day with no data marks full 24h as unknown; today stops at nowSec; future has no unknown", () => {
  const ref = new Date(2026, 11, 14, 14, 0, 0);
  const nowSec = Math.floor(ref.getTime() / 1000);
  const yesterday = dayBounds(-1, ref);
  const today = dayBounds(0, ref);
  const tomorrow = dayBounds(1, ref);

  const yTimeline = buildDayTimeline({
    ...yesterday,
    nowSec,
    entries: [],
    activeFocus: null,
    macEvents: [],
    browserSamples: [],
  });
  expect(yTimeline.blocks).toHaveLength(1);
  expect(yTimeline.blocks[0].category).toBe("unknown");
  expect(yTimeline.unknownSeconds).toBe(86400);
  expect(yTimeline.knownSeconds).toBe(0);

  const tTimeline = buildDayTimeline({
    ...today,
    nowSec,
    entries: [],
    activeFocus: null,
    macEvents: [],
    browserSamples: [],
  });
  expect(tTimeline.blocks).toHaveLength(1);
  expect(tTimeline.blocks[0].category).toBe("unknown");
  expect(tTimeline.unknownSeconds).toBe(14 * 3600);

  const fTimeline = buildDayTimeline({
    ...tomorrow,
    nowSec,
    entries: [],
    activeFocus: null,
    macEvents: [],
    browserSamples: [],
  });
  expect(fTimeline.blocks).toHaveLength(0);
  expect(fTimeline.unknownSeconds).toBe(0);
});

test("overnight sleep clips across midnight and manual entries split Mac activity", () => {
  const day1Date = new Date(2026, 11, 13, 12, 0, 0);
  const day1 = dayBounds(0, day1Date);
  const day2 = dayBounds(1, day1Date);
  const nowSec = day2.until + 3600;

  const sleepStart = day1.until - 3600; // 23:00 day 1
  const sleepEnd = day2.day + 7 * 3600; // 07:00 day 2

  const entries = [
    {
      id: 1,
      start_ts: sleepStart,
      end_ts: sleepEnd,
      category: "sleep" as const,
      title: "Night sleep",
      project: null,
      notes: "",
      source: "sleep_import" as const,
      external_id: "sleep/1",
    },
    {
      id: 2,
      start_ts: day2.day + 10 * 3600,
      end_ts: day2.day + 11 * 3600,
      category: "health" as const,
      title: "Gym",
      project: "Personal",
      notes: "",
      source: "manual" as const,
      external_id: null,
    },
  ];

  const macEvents = [
    {
      start: day2.day + 9 * 3600,
      end: day2.day + 12 * 3600,
      kind: "active" as const,
      app: "Cursor",
      bundle: "com.todesktop.230313mzl4w4u92",
      title: "",
    },
  ];

  const d1 = buildDayTimeline({
    ...day1,
    nowSec,
    entries,
    activeFocus: null,
    macEvents: [],
    browserSamples: [],
  });
  expect(d1.sleepSeconds).toBe(3600);
  expect(d1.unknownSeconds).toBe(86400 - 3600);

  const d2 = buildDayTimeline({
    ...day2,
    nowSec,
    entries,
    activeFocus: null,
    macEvents,
    browserSamples: [],
  });
  expect(d2.sleepSeconds).toBe(7 * 3600);
  expect(d2.totalsByCategory.health).toBe(3600);
  expect(d2.totalsByCategory.work).toBe(2 * 3600);
  expect(d2.unknownSeconds).toBe(86400 - 10 * 3600);
  // Ensure blocks do not overlap
  for (let i = 1; i < d2.blocks.length; i++) {
    expect(d2.blocks[i].start).toBeGreaterThanOrEqual(d2.blocks[i - 1].end);
  }
});

test("live focus overrides Mac activity, Mac sleep/locked stays unknown with hints, and browser samples refine Chrome", () => {
  const ref = new Date(2026, 11, 14, 15, 0, 0);
  const { day, until } = dayBounds(0, ref);
  const nowSec = day + 15 * 3600;

  const timeline = buildDayTimeline({
    day,
    until,
    nowSec,
    entries: [],
    activeFocus: {
      id: 7,
      title: "Ship Calendar",
      project: "Essor",
      started: day + 14 * 3600,
    },
    macEvents: [
      {
        start: day + 1 * 3600,
        end: day + 1 * 3600,
        kind: "sleep",
        app: "",
        title: "",
      },
      {
        start: day + 8 * 3600,
        end: day + 8 * 3600,
        kind: "wake",
        app: "",
        title: "",
      },
      {
        start: day + 9 * 3600,
        end: day + 9 * 3600 + 30,
        kind: "active",
        app: "Google Chrome",
        title: "",
      },
      {
        start: day + 9 * 3600 + 60,
        end: day + 9 * 3600 + 180,
        kind: "active",
        app: "Google Chrome",
        title: "",
      },
      {
        start: day + 10 * 3600,
        end: day + 10 * 3600 + 300,
        kind: "locked",
        app: "",
        title: "",
      },
      {
        start: day + 14 * 3600,
        end: day + 14 * 3600 + 1800,
        kind: "active",
        app: "Slack",
        title: "",
      },
    ],
    browserSamples: [
      { minute: Math.floor((day + 9 * 3600) / 60), host: "github.com" },
      { minute: Math.floor((day + 9 * 3600 + 60) / 60), host: "github.com" },
      { minute: Math.floor((day + 9 * 3600 + 120) / 60), host: "youtube.com" },
      { minute: Math.floor((day + 11 * 3600) / 60), host: "example.org" },
    ],
  });

  const sleepGap = timeline.blocks.find(
    (b) => b.category === "unknown" && b.start <= day + 2 * 3600 && b.end >= day + 7 * 3600,
  );
  expect(sleepGap?.subtitle).toContain("Mac asleep");

  const lockedGap = timeline.blocks.find(
    (b) => b.category === "unknown" && b.start <= day + 10 * 3600 && b.end >= day + 10 * 3600 + 300,
  );
  expect(lockedGap?.subtitle).toContain("Locked");

  expect(timeline.totalsByCategory.focus).toBe(3600);
  expect(timeline.totalsByCategory.communication).toBe(0);
  // Chrome 9:00-9:00:30 + 9:01-9:02 (github.com -> work, coalesced across 30s gap) = 120s
  expect(timeline.totalsByCategory.work).toBe(120);
  // Chrome 9:02-9:03 (youtube.com -> rest) = 60s
  expect(timeline.totalsByCategory.rest).toBe(60);
  // Standalone browser sample at 11:00 = 60s
  expect(timeline.totalsByCategory.browsing).toBe(60);
  expect(timeline.knownSeconds + timeline.unknownSeconds).toBe(15 * 3600);
  for (let i = 1; i < timeline.blocks.length; i++) {
    expect(timeline.blocks[i].start).toBeGreaterThanOrEqual(timeline.blocks[i - 1].end);
  }
});

test("parseSleepImport parses ISO, Unix seconds, and Unix ms and rejects invalid inputs", () => {
  const records = parseSleepImport(
    JSON.stringify({
      sleep: [
        {
          id: "oura-1",
          bedtime_start: "2026-12-13T23:15:00Z",
          bedtime_end: "2026-12-14T07:05:00Z",
          stage: "sleep",
          notes: "Restful",
        },
        {
          start_ts: 1797202800000,
          end_ts: 1797231600000,
        },
      ],
    }),
  );
  expect(records).toHaveLength(2);
  expect(records[0].external_id).toBe("sleep/oura-1");
  expect(records[0].notes).toContain("Restful");
  expect(records[1].start_ts).toBe(1797202800);
  expect(records[1].external_id).toBe("sleep/1797202800-1797231600");

  expect(() => parseSleepImport("{bad")).toThrow();
  expect(() => parseSleepImport(JSON.stringify([{ start: 200, end: 100 }]))).toThrow();
});

test("toLocalDateTimeInput and fromLocalDateTimeInput round-trip minute precision", () => {
  const ts = Math.floor(new Date(2026, 11, 14, 9, 45, 0).getTime() / 1000);
  const formatted = toLocalDateTimeInput(ts);
  expect(formatted).toBe("2026-12-14T09:45");
  expect(fromLocalDateTimeInput(formatted)).toBe(ts);
});
