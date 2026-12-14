export type ActivityEvent = {
  start: number;
  end: number;
  kind: "active" | "idle" | "locked" | "excluded" | "sleep" | "wake";
  app: string;
  bundle?: string;
  title: string;
};

export function dayBounds(offset: number, date = new Date()) {
  const local = new Date(date);
  local.setHours(0, 0, 0, 0);
  local.setDate(local.getDate() + offset);
  const day = local.getTime() / 1000;
  local.setDate(local.getDate() + 1);
  return { day, until: local.getTime() / 1000 };
}

export function totals(events: ActivityEvent[], day: number, until: number) {
  const apps = new Map<string, number>();
  let active = 0,
    idle = 0;
  const rows = events.map((event) => {
    const start = Math.max(day, event.start);
    const seconds = Math.max(0, Math.min(event.end, until) - start);
    if (event.kind === "active") {
      active += seconds;
      apps.set(event.app, (apps.get(event.app) ?? 0) + seconds);
    } else if (event.kind === "idle") idle += seconds;
    return { ...event, start, seconds };
  });
  return { active, idle, apps: [...apps].sort((a, b) => b[1] - a[1]), rows };
}

export function elapsed(seconds: number) {
  if (seconds < 60) return seconds + "s";
  const minutes = Math.floor(seconds / 60);
  return minutes < 60
    ? minutes + "m"
    : Math.floor(minutes / 60) + "h " + (minutes % 60) + "m";
}
