import core from "./runtime.generated.js";

function scratch<T>(bytes: number, run: (pointer: number) => T): T {
  const pointer = core.blood_alloc(bytes, 16) >>> 0;
  if (!pointer) throw new Error("Unable to allocate Blood workspace");
  try {
    return run(pointer);
  } finally {
    core.blood_free(pointer, bytes);
  }
}

function domainCheck(value: string, check: typeof core.validDomain): boolean {
  if (!value) return false;
  return scratch(value.length, (pointer) => {
    const bytes = new Uint8Array(core.memory.buffer, pointer, value.length);
    for (let i = 0; i < value.length; i++) {
      const code = value.charCodeAt(i);
      if (code > 127) return false;
      bytes[i] = code;
    }
    return check(pointer, value.length) === 1;
  });
}

export function validDomain(domain: string) {
  return domainCheck(domain, core.validDomain);
}

export function sampleAllowed(host: string, excluded: string[]) {
  return domainCheck([host, ...excluded].join("\n"), core.sampleAllowed);
}

type Span = { startSec: number; endSec: number };

function intervals(length: number, run: (ptr: number, view: Float64Array) => number) {
  return scratch(length * 8, (ptr) => {
    const view = new Float64Array(core.memory.buffer, ptr, length);
    const written = run(ptr, view);
    if (written < 0 || written > length || written % 2 !== 0)
      throw new Error("Invalid interval count");
    const result: Span[] = [];
    for (let i = 0; i < written; i += 2) result.push({ startSec: view[i], endSec: view[i + 1] });
    return result;
  });
}

export function subtractIntervals(start: number, end: number, blockers: Span[]) {
  const sorted = [...blockers].sort((a, b) => a.startSec - b.startSec);
  return intervals(sorted.length * 2 + 2, (ptr, view) => {
    sorted.forEach((span, i) => {
      view[i * 2] = span.startSec;
      view[i * 2 + 1] = span.endSec;
    });
    return core.uncovered(start, end, ptr, view.length);
  });
}

export function sleepSpans(day: Span, bed: number, wake: number) {
  return intervals(4, (ptr, view) =>
    core.sleepSpans(day.startSec, day.endSec, bed, wake, ptr, view.length),
  );
}

export function activityWindows(days: number, hits: number[]) {
  return intervals(hits.length, (ptr, view) => {
    view.set(hits);
    return core.activityWindows(days, ptr, view.length);
  }).map(({ startSec: startMinute, endSec: endMinute }) => ({
    startMinute,
    endMinute,
    label:
      startMinute < 720
        ? "Typical morning activity"
        : startMinute < 1020
          ? "Typical afternoon activity"
          : "Typical evening activity",
  }));
}

export function positionEvents<T extends Span>(sorted: T[]) {
  if (!sorted.length) return [];
  return scratch(sorted.length * 5 * 8, (ptr) => {
    const view = new Float64Array(core.memory.buffer, ptr, sorted.length * 5);
    sorted.forEach((event, i) => {
      view[i * 5] = event.startSec;
      view[i * 5 + 1] = event.endSec;
    });
    if (core.positionEvents(ptr, view.length) !== 0) throw new Error("Invalid event buffer");
    return sorted.map((event, i) => ({
      ...event,
      lane: view[i * 5 + 2],
      laneCount: view[i * 5 + 3],
    }));
  });
}

export function inWindow(minute: number, start: number, end: number) {
  return core.inWindow(minute, start, end) === 1;
}

const meals = ["Breakfast", "Lunch", "Snack", "Dinner"];

export function mealBucketLabel(minute: number) {
  return meals[core.mealBucket(minute)];
}

export function mealPatterns(samples: number[]) {
  const size = samples.length + 16;
  return scratch(size * 8, (ptr) => {
    const view = new Float64Array(core.memory.buffer, ptr, size);
    view.set(samples);
    const n = core.mealPatterns(ptr, size);
    if (n < 0 || n > 16 || n % 4 !== 0) throw new Error("Invalid meal samples");
    const result = [];
    for (let i = samples.length; i < samples.length + n; i += 4) {
      result.push({
        label: meals[view[i]],
        minuteOfDay: view[i + 1],
        count: view[i + 2],
        avgCalories: view[i + 3] < 0 ? null : view[i + 3],
      });
    }
    return result;
  });
}
