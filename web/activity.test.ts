import { expect, test } from "bun:test";
import { dayBounds, totals } from "./activity";

test("local day boundaries meet across midnight", () => {
  const date = new Date(2026, 2, 29, 17);
  expect(dayBounds(-1, date).until).toBe(dayBounds(0, date).day);
  expect(new Date(dayBounds(0, date).until * 1000).getHours()).toBe(0);
});

test("clips intervals to this day and separates idle, locked and excluded time", () => {
  const event = {
    app: "Editor",
    title: "",
    kind: "active",
    start: 0,
    end: 15,
  } as const;
  const result = totals(
    [
      event,
      { ...event, start: 15, end: 20, kind: "idle" },
      { ...event, start: 20, end: 23, kind: "locked" },
      { ...event, start: 23, end: 25, kind: "excluded" },
      { ...event, start: 25, end: 40 },
    ],
    10,
    30,
  );
  expect(result.active).toBe(10);
  expect(result.idle).toBe(5);
  expect(result.apps).toEqual([["Editor", 10]]);
});
