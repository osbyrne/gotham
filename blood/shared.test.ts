import { expect, test } from "bun:test";
import {
  activityWindows,
  inWindow,
  mealPatterns,
  positionEvents,
  sampleAllowed,
  sleepSpans,
  subtractIntervals,
  validDomain,
} from "./shared";

test("the compiled module rejects malformed and private domains", () => {
  for (const host of ["", "a..b", "é.com", ".com", "a.", "a/b", "a b"]) {
    expect(validDomain(host)).toBe(false);
  }
  expect(validDomain("xn--caf-dma.example")).toBe(true);
  expect(sampleAllowed("www.example.com", ["example.com"])).toBe(false);
  expect(sampleAllowed("notexample.com", ["example.com"])).toBe(true);
  for (const host of ["host.local", "localhost", "a.localhost", "10.0.0.7", "::1"]) {
    expect(sampleAllowed(host, [])).toBe(false);
  }
});

test("sleep windows include their endpoints and use the actual day boundary", () => {
  const day = { startSec: 0, endSec: 25 * 3600 };
  expect(inWindow(300, 1350, 300)).toBe(true);
  expect(inWindow(301, 1350, 300)).toBe(false);
  expect(sleepSpans(day, 1350, 300)).toEqual([
    { startSec: 0, endSec: 18000 },
    { startSec: 81000, endSec: 90000 },
  ]);
  expect(sleepSpans(day, 900, 900)).toEqual([]);
});

test("unsorted blockers and short gaps do not count as estimated activity", () => {
  expect(
    subtractIntervals(0, 3600, [
      { startSec: 2100, endSec: 2400 },
      { startSec: 600, endSec: 1600 },
      { startSec: 700, endSec: 1300 },
    ]),
  ).toEqual([
    { startSec: 0, endSec: 600 },
    { startSec: 2400, endSec: 3600 },
  ]);
  const hits = Array(48).fill(0);
  hits[0] = hits[1] = hits[47] = 3;
  hits[2] = 2;
  expect(activityWindows(10, hits).map((w) => [w.startMinute, w.endMinute])).toEqual([
    [0, 60],
    [1410, 1440],
  ]);
});

test("meal summaries use the upper median and ignore missing calories", () => {
  expect(mealPatterns([660, 300, 385, 0, 430, 403, 930, 0])).toEqual([
    { label: "Breakfast", minuteOfDay: 430, count: 2, avgCalories: 403 },
    { label: "Lunch", minuteOfDay: 660, count: 1, avgCalories: 300 },
    { label: "Snack", minuteOfDay: 930, count: 1, avgCalories: null },
  ]);
});

test("larger calendars can grow the heap and release the buffer", () => {
  const events = Array.from({ length: 4000 }, (_, i) => ({ startSec: i, endSec: i + 2 }));
  const layout = positionEvents(events);
  expect(layout[3999]).toMatchObject({ lane: 1, laneCount: 2 });
  expect(sampleAllowed("example.com", [])).toBe(true);
  expect(positionEvents(events.slice(0, 1))[0].laneCount).toBe(1);
});
