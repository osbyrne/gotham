import { invoke, isTauri } from "@tauri-apps/api/core";
import { dayBounds, totals, elapsed } from "./activity";
import {
  CATEGORIES,
  buildDayTimeline,
  dayOffsetFromToday,
  emptyCategoryTotals,
  formatRange,
  fromLocalDateTimeInput,
  parseSleepImport,
  rangeDays,
  toLocalDateTimeInput,
} from "./calendar";
import { api } from "./api";
import { pages } from "./navigation";
if (import.meta.env.DEV) import("virtual:stylex:runtime");

const $ = (s) => document.querySelector(s);
const esc = (v) =>
  String(v ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
const icon = (name, size = 18) =>
  `<svg width="${size}" height="${size}" aria-hidden="true"><use href="/icons.svg#${name}"/></svg>`;
const btn = (op, text, cls = "", id = "", label = "") =>
  `<button type="button" class="${cls}" data-op="${op}" data-id="${esc(id)}" ${label ? `aria-label="${esc(label)}" title="${esc(label)}"` : ""}>${text}</button>`;
const date = (v, options = { month: "short", day: "numeric" }) =>
  new Date(v.slice(0, 10) + "T12:00:00").toLocaleDateString("en-US", options);
const dialog = $("dialog");
let state,
  page = "now",
  filter = "Open",
  scope = "",
  query = "",
  source = "",
  items = [],
  loaded = false,
  missing = [],
  github = false,
  busy = false,
  toastTimer,
  limit = 60,
  calMode = "day",
  calOffset = 0,
  calCategory = "",
  calBlocks = [],
  calScrolled = false,
  calRequest = 0,
  calData = null;
const project = (name) => state.projects.find((p) => p.name === name);
const badge = (name) => `<span class="badge">${esc(name)}</span>`;
const openTasks = () =>
  state.tasks.filter((t) => !t.done && !t.paused && !t.later);
const opts = (values, selected) =>
  values
    .map(
      (v) => `<option ${v === selected ? "selected" : ""}>${esc(v)}</option>`,
    )
    .join("");
const due = (t) =>
  !t.due || t.done
    ? ""
    : `<span class="${t.due <= state.day ? "urgent" : ""}">${t.due === state.day ? "Due today" : "Due " + date(t.due)}</span>`;
const duration = (t) => `<span>${icon("clock-3", 14)} ${t.minutes} min</span>`;
function toast(text, undo = "") {
  clearTimeout(toastTimer);
  $("#toast").innerHTML =
    esc(text) + (undo ? btn("restore", "Undo", "", undo) : "");
  $("#toast").className = "show";
  toastTimer = setTimeout(() => ($("#toast").className = ""), 4500);
}

async function send(data = { op: "read" }, message = "", undo = "") {
  if (busy) return;
  busy = true;
  try {
    try {
      state = await api("plan", { ...data, revision: state?.plan.revision });
    } catch (error) {
      if (error.message !== "conflict") throw error;
      state = await api("plan", { op: "read" });
      render();
      throw Error("Plan changed elsewhere. Check your changes and retry.");
    }
    dialog.close();
    render();
    if (import.meta.hot && data.op === "read" && $("#view").childElementCount)
      import.meta.hot.send(
        "gotham:plan-rendered",
        isTauri() ? "desktop" : "web",
      );
    if (data.op === "import")
      toast(
        `Added ${state.added} tasks. Skipped ${data.tasks.length - state.added} duplicates.`,
      );
    else if (message) toast(message, undo);
  } catch (e) {
    if (dialog.open) $("#error").textContent = e.message;
    else toast(e.message);
  } finally {
    busy = false;
  }
}
function go(name, projectName = "") {
  page = name;
  scope = projectName;
  filter = "Open";
  query = "";
  limit = 60;
  source = "";
  dismissSidebar();
  window.scrollTo(0, 0);
  render();
}
function render() {
  const active = openTasks();
  document.title = pages[page][1] + " · Gotham";
  Object.assign($("gotham-navigation"), {
    current: scope ? "" : page,
    count: active.length,
    projects: state.projects,
    scope,
  });
  $("gotham-toolbar").page = page;
  if (page !== "calendar") calScrolled = false;
  $("#view").innerHTML = {
    now,
    inbox,
    tasks,
    calendar,
    projects,
    library,
    review,
    activity,
    health,
  }[page]();
  if (page === "inbox") refreshInbox();
  if (page === "calendar") refreshCalendar();
  if (page === "activity") refreshActivity();
  if (page === "health") refreshHealth();
  if (page === "library" && !loaded) loadLibrary();
  if (page === "tasks" || page === "library") list();
  tick();
}

function row(t) {
  return `<div class="task ${t.done ? "done" : ""}">${btn(t.done ? "restore" : "done", icon(t.done ? "circle-check" : "circle", 21), "icon complete", t.id, (t.done ? "Reopen " : "Complete ") + t.title)}
 <button class="task-info" data-op="edit" data-id="${t.id}"><strong>${esc(t.title)}</strong><small>${t.decision ? "Decision" : ""} ${badge(t.project)} ${t.priority ? icon("flag", 13) : ""} ${due(t)} ${t.later ? "Until " + date(t.deferred) : ""} ${t.paused ? "Paused" : ""} ${t.source === "Local" ? "" : esc(t.source)}</small></button>
 ${duration(t)}
 ${t.done || t.paused ? btn("edit", icon("chevron-right"), "icon", t.id, "Open task") : t.later ? btn("restore", "Restore", "link", t.id) : btn(t.started ? "pause" : "start", icon(t.started ? "pause" : "play", 16), "icon start", t.id, (t.started ? "Pause " : "Start ") + t.title)}</div>`;
}
function followUp(t, rating) {
  if (t?.started) return "";
  if (rating === "unhelpful") {
    return `<p>Change task?</p><div class="buttons">${btn("edit", "Adjust task", "chip", t.id)}${btn("page", "Choose another", "chip", "tasks")}</div>`;
  }
  if (state.plan.checked !== state.day) return "";
  const stalled = state.projects.find(
    (p) =>
      p.status === "stalled" &&
      !p.paused &&
      !openTasks().some((t) => t.project === p.name),
  );
  if (stalled)
    return `<p>${esc(stalled.name)} is stalled. What would unblock it?</p>${btn("new", "Add a next step", "chip", stalled.name)}`;
  if (!t) return "";
  const goal = project(t.project);
  if (!goal.outcome)
    return `<p>What would count as progress for ${esc(t.project)} this week?</p>${btn("project", "Set outcome", "chip", t.project)}`;
  return `<p>Weekly outcome · ${esc(goal.outcome)}</p>${btn("project", "Review progress", "chip", t.project)}`;
}
function now() {
  const [t, ...rest] = openTasks();
  const rating = state.ratings.find(
    (x) => x.id === state.day + "/" + t?.id,
  )?.review;
  const cap = state.plan.checked === state.day ? state.plan.capacity : null;
  const over = t && cap && t.minutes > cap;
  const completed = state.tasks.filter((t) =>
    t.done?.startsWith(state.day),
  ).length;
  const backlog = state.tasks.filter((t) => !t.done && t.later).length;
  return `<section class="copy">
 <div class="between"><span class="meta">${t?.started ? "In focus" : t?.decision ? "Decision needed" : "Up next"}</span><small>${date(state.day, { weekday: "long", month: "short", day: "numeric" })}</small></div>
 ${
   t
     ? `<h1>${esc(t.title)}</h1>
 <div class="inline">${badge(t.project)} ${duration(t)} ${due(t)} ${t.source === "Suggestion" ? "Suggested" : ""} ${t.started ? '<b id="timer"></b>' : ""}</div>
 ${t.notes ? `<p>${esc(t.notes)}</p>` : ""}
 ${over && !t.started ? '<p class="warning">Exceeds your available time.</p>' : ""}
 <div class="buttons">${btn(t.started || t.decision ? "done" : "start", icon(t.started || t.decision ? "check" : "play", 16) + (t.decision ? "Decide" : t.started ? "Complete" : "Start"), "primary", t.id)}
 ${btn(t.started ? "pause" : "later", icon(t.started ? "pause" : "calendar-clock", 16) + (t.started ? "Pause" : "Tomorrow"), "secondary", t.id)}
 ${btn("edit", icon("ellipsis", 20), "icon", t.id, "Edit task")}</div>`
     : `<h1>No tasks ready</h1>${backlog ? `<p>${backlog} deferred</p>` : ""}`
 }
 </section>
 ${t ? `<div class="reason">${btn("why", "Why this task? " + icon("chevron-down", 14), "link", t.id)}<div class="inline">${rating ? "Feedback saved" : "Useful?"} ${btn("helpful", icon("thumbs-up", 15), "icon " + (rating === "helpful" ? "on" : ""), t.id, "Helpful")}${btn("unhelpful", icon("thumbs-down", 15), "icon " + (rating === "unhelpful" ? "on" : ""), t.id, "Not helpful")}</div></div>` : ""}
 <div class="split"><div><div class="between"><h3>Queue</h3>${btn("page", "All tasks " + icon("arrow-right", 14), "link", "tasks")}</div>
 ${rest.slice(0, 4).map(row).join("") || '<p class="empty">No other tasks ready.</p>'}</div>
 <div class="checkin"><h3>Available time</h3>
 <div class="buttons">${[15, 30, 60, null].map((m) => btn("capacity", m ? m + " min" : "Flexible", "chip " + (state.plan.checked === state.day && m === cap ? "chosen" : ""), m ?? 0)).join("")}</div>
 ${followUp(t, rating)}<div class="summary">${icon("check-check", 17)} ${completed} completed today</div></div></div>`;
}
function title(name, sub, action = "") {
  return `<div class="heading"><div><h1>${esc(name)}</h1>${sub ? `<p>${esc(sub)}</p>` : ""}</div>${action}</div>`;
}
const search = () =>
  `<label class="search">${icon("search", 17)}<input id="query" type="search" value="${esc(query)}" placeholder="Search ${page === "tasks" ? "tasks" : "the library"}" aria-label="Search"></label>`;
function tasks() {
  return (
    title(
      scope || "Tasks",
      "",
      scope
        ? btn("project", "Edit project", "secondary", scope)
        : btn(
            "import",
            icon("upload", 16) + " Import Google Tasks",
            "secondary",
          ),
    ) +
    `<div class="tools">${["Open", "Tomorrow", "Decisions", "Completed", "All"].map((f) => btn("filter", f, filter === f ? "chip chosen" : "chip", f)).join("")}${search()}</div><div id="results"></div>`
  );
}
function calendar() {
  return '<div id="calendar-view"><p class="empty">Loading calendar…</p></div>';
}

const HOUR_PX = 48;
const categoryMeta = (id) =>
  CATEGORIES.find((c) => c.id === id) || CATEGORIES[CATEGORIES.length - 1];

async function refreshCalendar() {
  const request = ++calRequest;
  const grid = $("#cal-grid");
  const prevScrollTop = grid && calScrolled ? grid.scrollTop : null;
  const range = rangeDays(calMode, calOffset);
  const nowSec = Math.floor(Date.now() / 1000);
  try {
    const calRes = await api("calendar", {
      op: "read",
      start: range.start,
      end: range.end,
    });
    let macEvents = [];
    let macEnabled = false;
    const hasMacActivity = isTauri() && navigator.platform.startsWith("Mac");
    if (
      hasMacActivity &&
      range.start >= nowSec - 32 * 86400 &&
      range.start < nowSec
    ) {
      try {
        const act = await invoke("activity", {
          action: "read",
          day: range.start,
          until: range.end,
        });
        macEvents = act.events || [];
        macEnabled = !!act.enabled;
      } catch {
        macEvents = [];
      }
    }
    if (page !== "calendar" || request !== calRequest) return;

    const timelines = range.days.map((d) =>
      buildDayTimeline({
        day: d.day,
        until: d.until,
        nowSec,
        entries: calRes.entries || [],
        activeFocus: calRes.active_focus || null,
        macEvents,
        browserSamples: calRes.browser_samples || [],
      }),
    );

    const totals = emptyCategoryTotals();
    let knownSeconds = 0,
      unknownSeconds = 0,
      sleepSeconds = 0;
    for (const t of timelines) {
      knownSeconds += t.knownSeconds;
      unknownSeconds += t.unknownSeconds;
      sleepSeconds += t.sleepSeconds;
      for (const c of CATEGORIES) {
        totals[c.id] += t.totalsByCategory[c.id];
      }
    }

    calData = {
      range,
      timelines,
      totals,
      knownSeconds,
      unknownSeconds,
      sleepSeconds,
      nowSec,
      hasMacActivity,
      macEnabled,
    };
    renderCalendar(prevScrollTop);
  } catch (error) {
    if (page === "calendar") {
      if ($("#calendar-view"))
        $("#calendar-view").textContent = "Calendar unavailable.";
      toast(error.message || String(error));
    }
  }
}

function renderCalendar(restoreScrollTop = null) {
  if (page !== "calendar" || !calData) return;
  const {
    timelines,
    totals,
    knownSeconds,
    unknownSeconds,
    sleepSeconds,
    nowSec,
    hasMacActivity,
    macEnabled,
  } = calData;

  calBlocks = [];
  const totalElapsed = knownSeconds + unknownSeconds;
  const unknownPct =
    totalElapsed > 0 ? Math.round((unknownSeconds / totalElapsed) * 100) : 0;

  const first = timelines[0];
  const last = timelines[timelines.length - 1];
  const rangeLabel =
    timelines.length === 1
      ? first.date.toLocaleDateString("en-US", {
          weekday: "long",
          month: "short",
          day: "numeric",
          year: "numeric",
        })
      : `${first.date.toLocaleDateString("en-US", { month: "short", day: "numeric" })} - ${last.date.toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" })}`;

  const sourceNote = hasMacActivity
    ? macEnabled
      ? "Mac capture, focus sessions, browser and manual logs"
      : "Focus sessions, browser and manual logs · Mac capture paused"
    : "Focus sessions, browser samples and manual logs";

  const hoursHtml = Array.from({ length: 24 }, (_, h) => {
    const label = `${String(h).padStart(2, "0")}:00`;
    return `<div class="cal-hour">${label}</div>`;
  }).join("");

  const todayIso = dayOffsetFromToday(new Date()) === 0
    ? rangeDays("day", 0).days[0].iso
    : "";

  const headCols = timelines
    .map((t) => {
      const isToday = t.iso === todayIso;
      const dayTitle = t.date.toLocaleDateString("en-US", {
        weekday: "short",
        day: "numeric",
      });
      return calMode === "week"
        ? `<button type="button" class="cal-day-head ${isToday ? "today" : ""}" data-op="cal-pick-day" data-id="${dayOffsetFromToday(t.date)}">${esc(dayTitle)}</button>`
        : `<div class="cal-day-head ${isToday ? "today" : ""}">${esc(
            t.date.toLocaleDateString("en-US", {
              weekday: "long",
              month: "short",
              day: "numeric",
            }),
          )}</div>`;
    })
    .join("");

  const dayColumns = timelines
    .map((t, dayIdx) => {
      const slots = Array.from({ length: 24 }, (_, h) =>
        `<button type="button" class="cal-slot" data-op="cal-slot" data-id="${dayIdx}:${h}" aria-label="Log activity at ${String(h).padStart(2, "0")}:00 on ${esc(t.iso)}"></button>`,
      ).join("");

      const blocksHtml = t.blocks
        .map((b) => {
          const idx = calBlocks.length;
          calBlocks.push(b);
          const top = ((b.start - t.day) / 3600) * HOUR_PX;
          const rawHeight = ((b.end - b.start) / 3600) * HOUR_PX;
          const height = Math.max(4, rawHeight);
          const dimmed = calCategory && b.category !== calCategory;
          const dur = elapsed(b.end - b.start);
          const rangeText = formatRange(b.start, b.end);
          const showTitle = height >= 20;
          const showSub = height >= 38 && (b.subtitle || b.notes);
          const tip = `${categoryMeta(b.category).label}: ${b.title} (${rangeText}, ${dur})${b.subtitle ? " · " + b.subtitle : ""}`;
          return `<button type="button" class="cal-block cat-${b.category}${dimmed ? " dimmed" : ""}${height < 18 ? " tiny" : ""}" data-op="cal-block" data-id="${idx}" style="top:${top.toFixed(1)}px;height:${height.toFixed(1)}px" title="${esc(tip)}" aria-label="${esc(tip)}">${
            showTitle
              ? `<span class="cal-block-head"><strong>${esc(b.title)}</strong><small>${esc(dur)}</small></span>`
              : ""
          }${showSub ? `<small class="cal-block-sub">${esc(b.subtitle || b.notes)}</small>` : ""}</button>`;
        })
        .join("");

      const nowLine =
        nowSec >= t.day && nowSec < t.until
          ? `<div class="cal-now" style="top:${(((nowSec - t.day) / 3600) * HOUR_PX).toFixed(1)}px" aria-hidden="true"></div>`
          : "";

      return `<div class="cal-col" style="height:${24 * HOUR_PX}px">${slots}${blocksHtml}${nowLine}</div>`;
    })
    .join("");

  const dayListHtml =
    calMode === "day"
      ? `<div class="cal-list"><h3>Day log</h3>${
          calBlocks
            .filter((b) => !calCategory || b.category === calCategory)
            .map((b) => {
              const idx = calBlocks.indexOf(b);
              const meta = categoryMeta(b.category);
              return `<button type="button" class="cal-list-row" data-op="cal-block" data-id="${idx}">
                <span class="cal-dot cat-dot-${b.category}"></span>
                <div class="cal-list-main">
                  <strong>${esc(b.title)}</strong>
                  <small>${esc(formatRange(b.start, b.end))} · ${esc(meta.shortLabel)}${b.subtitle ? " · " + esc(b.subtitle) : ""}</small>
                </div>
                <small>${b.category === "unknown" ? "Log" : esc(elapsed(b.end - b.start))}</small>
              </button>`;
            })
            .join("") || '<p class="empty">No blocks match this filter.</p>'
        }</div>`
      : "";

  const legendHtml = `<div class="cal-legend">${CATEGORIES.map(
    (c) =>
      `<button type="button" class="cal-pill ${calCategory === c.id ? "chosen" : ""}" data-op="cal-cat" data-id="${c.id}">
        <span class="cal-dot cat-dot-${c.id}"></span>
        <span>${esc(c.shortLabel)}</span>
        <small>${totals[c.id] ? esc(elapsed(totals[c.id])) : "0m"}</small>
      </button>`,
  ).join("")}</div>`;

  const gridHtml = `<div class="cal-shell ${calMode}">
    <div class="cal-head" style="--cols:${timelines.length}"><div class="cal-corner"></div>${headCols}</div>
    <div id="cal-grid" class="cal-grid" style="--cols:${timelines.length}">
      <div class="cal-hours">${hoursHtml}</div>
      ${dayColumns}
    </div>
  </div>`;

  $("#view").innerHTML =
    title(
      "Calendar",
      sourceNote,
      `<div class="buttons">
        ${hasMacActivity && !macEnabled ? btn("page", "Start Mac capture", "secondary", "activity") : ""}
        ${btn("cal-sleep-import", icon("moon", 16) + " Import sleep", "secondary")}
        ${btn("cal-new", icon("plus", 16) + " Log activity", "primary")}
      </div>`,
    ) +
    `<div class="tools">
      ${btn("cal-mode", "Day", calMode === "day" ? "chip chosen" : "chip", "day")}
      ${btn("cal-mode", "Week", calMode === "week" ? "chip chosen" : "chip", "week")}
      <span class="cal-nav-group">
        ${btn("cal-nav", icon("chevron-left", 16), "icon", "-1", "Previous")}
        <strong>${esc(rangeLabel)}</strong>
        ${btn("cal-nav", icon("chevron-right", 16), "icon", "1", "Next")}
        ${calOffset !== 0 ? btn("cal-nav", "Today", "link", "0") : ""}
      </span>
    </div>
    <div class="stats">
      <section class="panel"><small>Logged</small><h2>${knownSeconds ? esc(elapsed(knownSeconds)) : "0m"}</h2><small>${timelines.length === 1 ? "Accounted today" : "Across " + timelines.length + " days"}</small></section>
      <section class="panel"><small>Unknown</small><h2>${unknownSeconds ? esc(elapsed(unknownSeconds)) : "0m"}</h2><small>${totalElapsed > 0 ? unknownPct + "% of elapsed time" : "Future range"}</small></section>
      <section class="panel"><small>Sleep</small><h2>${sleepSeconds ? esc(elapsed(sleepSeconds)) : "Not logged"}</h2><small>${sleepSeconds ? "Sleep recorded" : "Log or import JSON"}</small></section>
    </div>
    ${legendHtml}
    ${calMode === "day" ? `<div class="cal-day-split">${gridHtml}${dayListHtml}</div>` : gridHtml}`;

  const renderedGrid = $("#cal-grid");
  if (renderedGrid) {
    if (restoreScrollTop !== null) {
      renderedGrid.scrollTop = restoreScrollTop;
    } else if (!calScrolled) {
      const targetHour =
        calOffset === 0 ? Math.min(Math.max(6, new Date().getHours() - 2), 18) : 7;
      renderedGrid.scrollTop = targetHour * HOUR_PX;
      calScrolled = true;
    }
  }
}

function calendarEntryModal(initial = {}) {
  const nowSec = Math.floor(Date.now() / 1000);
  const defaultStart = initial.start_ts ?? nowSec - 3600;
  const defaultEnd = initial.end_ts ?? nowSec;
  const category = initial.category || "personal";
  const categoryOptions = CATEGORIES.map(
    (c) =>
      `<option value="${c.id}" ${c.id === category ? "selected" : ""}>${esc(c.label)}</option>`,
  ).join("");
  const projectOptions = `<option value="">None</option>${opts(
    state.projects.map((p) => p.name),
    initial.project || "",
  )}`;
  modal(
    initial.id ? "Edit activity" : "Log activity",
    `<label>Title<input autofocus name="title" required maxlength="300" value="${esc(initial.title || "")}" placeholder="What were you doing?"></label>
     <div class="fields">
       <label>Category<select name="category">${categoryOptions}</select></label>
       <label>Project<select name="project">${projectOptions}</select></label>
     </div>
     <div class="fields">
       <label>Start<input name="start" type="datetime-local" required value="${esc(toLocalDateTimeInput(defaultStart))}"></label>
       <label>End<input name="end" type="datetime-local" required value="${esc(toLocalDateTimeInput(defaultEnd))}"></label>
     </div>
     <label>Notes<textarea name="notes" rows="3" maxlength="12000">${esc(initial.notes || "")}</textarea></label>`,
    initial.id ? "Save" : "Log activity",
    async (data) => {
      const titleText = data.title.trim();
      if (!titleText) throw Error("Enter a title.");
      const start_ts = fromLocalDateTimeInput(data.start);
      const end_ts = fromLocalDateTimeInput(data.end);
      if (start_ts === null || end_ts === null || end_ts <= start_ts) {
        throw Error("End time must be after start time.");
      }
      await api("calendar", {
        op: "save",
        entry: {
          id: initial.id || null,
          start_ts,
          end_ts,
          category: data.category,
          title: titleText,
          project: data.project || null,
          notes: data.notes || "",
        },
      });
      dialog.close();
      toast(initial.id ? "Activity updated" : "Activity logged");
      await refreshCalendar();
    },
    initial.id ? btn("cal-delete", "Delete", "danger", initial.id) : "",
  );
}

function sleepImportModal() {
  modal(
    "Import sleep data",
    `<p>Upload a JSON export or paste sleep intervals with <code>start</code> and <code>end</code> timestamps (ISO-8601 or Unix seconds/ms).</p>
     <label>JSON file<input name="file" type="file" accept=".json,application/json"></label>
     <label>Or paste JSON<textarea name="raw" rows="5" placeholder='[{"start":"2026-12-13T23:15:00Z","end":"2026-12-14T07:05:00Z"}]'></textarea></label>`,
    "Import sleep",
    async (data) => {
      const fileText = data.file && data.file.size ? await data.file.text() : "";
      const text = fileText || data.raw || "";
      if (!text.trim()) throw Error("Choose a JSON file or paste sleep JSON.");
      const entries = parseSleepImport(text);
      const res = await api("calendar", { op: "import_sleep", entries });
      dialog.close();
      toast(
        `Imported ${res.added} sleep interval${res.added === 1 ? "" : "s"}. Skipped ${res.skipped} duplicate${res.skipped === 1 ? "" : "s"}.`,
      );
      await refreshCalendar();
    },
  );
}

function openCalendarBlock(block) {
  if (!block) return;
  if (block.source === "gap") {
    const startHour = new Date(block.start * 1000).getHours();
    const duration = block.end - block.start;
    const looksLikeSleep =
      block.subtitle.includes("Mac asleep") ||
      (duration >= 3 * 3600 && (startHour >= 21 || startHour <= 6));
    calendarEntryModal({
      start_ts: block.start,
      end_ts: block.end,
      category: looksLikeSleep ? "sleep" : "personal",
      title: looksLikeSleep ? "Sleep" : "",
    });
    return;
  }
  if (block.editable && block.entryId) {
    calendarEntryModal({
      id: block.entryId,
      start_ts: block.entryStartTs ?? block.start,
      end_ts: block.entryEndTs ?? block.end,
      category: block.category,
      title: block.title,
      project: block.project,
      notes: block.notes,
    });
    return;
  }
  if (block.source === "live_focus") {
    modal(
      "Active focus session",
      `<p><strong>${esc(block.title)}</strong></p>
       <p>${esc(formatRange(block.start, block.end))} (${esc(elapsed(block.end - block.start))})</p>
       <small>Currently running on Today. When you pause or complete it, the session stays logged here.</small>`,
      "Go to Today",
      () => {
        dialog.close();
        go("now");
      },
    );
    return;
  }
  const breakdown = block.details
    .map(
      (d) =>
        `<div class="record"><div>${esc(d.label)}</div><strong>${esc(elapsed(d.seconds))}</strong></div>`,
    )
    .join("");
  modal(
    block.title,
    `<p>${esc(categoryMeta(block.category).label)} · ${esc(formatRange(block.start, block.end))} (${esc(elapsed(block.end - block.start))})</p>
     <small>${block.source === "mac" ? "Recorded on this Mac" : "Recorded by Chrome extension"}</small>
     ${breakdown ? `<div class="cal-breakdown">${breakdown}</div>` : ""}`,
    "Override / Reclassify",
    () => {
      calendarEntryModal({
        start_ts: block.start,
        end_ts: block.end,
        category: block.category === "unknown" ? "work" : block.category,
        title: block.category === "unknown" ? block.details[0]?.label || "" : block.title,
      });
    },
  );
}

function projects() {
  return (
    title(
      "Projects",
      "",
      btn("project", icon("plus", 16) + " New project", "secondary"),
    ) +
    `<div class="cards">${state.projects
      .map((p) => {
        const group = state.tasks.filter((t) => t.project === p.name);
        return `<section class="panel"><div class="between"><h3>${esc(p.name)}</h3>${btn("project", icon("pencil", 16), "icon", p.name, "Edit " + p.name)}</div>
 <p>${esc(p.outcome || "No outcome set this week.")}</p>
 <small>${p.paused ? "Paused" : p.status ? esc(p.status) : "Active"} ${esc(p.evidence)}</small>
 <div class="between">${btn("scope", group.filter((t) => !t.done).length + " open tasks " + icon("arrow-right", 14), "link", p.name)}${btn("new", icon("plus", 16), "icon", p.name, "New task for " + p.name)}</div></section>`;
      })
      .join("")}</div>`
  );
}
let offset = 0,
  activityRequest = 0;
function activity() {
  return '<p id="activity">Loading activity…</p>';
}
async function refreshActivity(action = "read") {
  const request = ++activityRequest;
  const { day, until } = dayBounds(offset);
  try {
    const data = await invoke("activity", { action, day, until });
    if (page !== "activity" || request !== activityRequest) return;
    const { active, idle, apps, rows } = totals(data.events, day, until);
    const toggle = (id, on, label) =>
      btn(
        "capture",
        label + " · " + (on ? "On" : "Off"),
        on ? "chip chosen" : "chip",
        id + (on ? "-off" : "-on"),
      );
    const labels = {
      locked: "Locked or display asleep",
      idle: "Idle",
      wake: "Mac woke",
      sleep: "Mac went to sleep",
      excluded: "Excluded",
    };
    const time = new Intl.DateTimeFormat(undefined, {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    });
    const stamp = new Date(day * 1000).toLocaleDateString(undefined, {
      weekday: "short",
      month: "short",
      day: "numeric",
    });
    const selected = document.activeElement?.dataset;
    $("#view").innerHTML =
      title(
        "Activity",
        data.failed
          ? "Could not save activity."
          : data.enabled
            ? "Recording on this Mac · History kept until cleared"
            : "Capture paused · History kept until cleared",
        btn(
          "capture",
          data.enabled ? "Pause capture" : "Start capture",
          "primary",
          data.enabled ? "pause" : "start",
        ),
      ) +
      `<div class="tools">${toggle("titles", data.titles, "Window titles")}
 ${data.titles && !data.trusted ? btn("accessibility", "Open System Settings", "secondary") : ""}
 ${toggle("login", data.login, "Open at login")}${btn("capture", "Clear history", "link", "clear")}</div>
 <div class="tools">${offset > -30 ? btn("day", "←", "icon", "-1", "Previous day") : ""}<strong>${stamp}</strong>${offset < 0 ? btn("day", icon("chevron-right"), "icon", "1", "Next day") + btn("day", "Today", "link", "0") : ""}</div>
 <div class="stats">${[
   ["Active", elapsed(active)],
   ["Idle", elapsed(idle)],
   ["Apps", apps.length],
 ]
   .map(
     ([label, value]) =>
       `<section class="panel"><small>${label}</small><h2>${value}</h2></section>`,
   )
   .join("")}</div>
 <div class="split"><div><h3>Timeline</h3>${
   rows
     .slice(0, limit)
     .map(
       (r) =>
         `<div class="record"><small>${time.format(r.start * 1000)}</small><div><strong>${esc(r.app || labels[r.kind])}</strong><small>${esc(r.title)}</small></div><small>${r.seconds ? elapsed(r.seconds) : ""}</small></div>`,
     )
     .join("") || '<p class="empty">No activity recorded this day.</p>'
 }
 ${rows.length > limit ? btn("capture", "Show more", "secondary", "more") : ""}</div>
 <div><h3>Active time by app</h3>${apps.map(([app, seconds]) => `<div class="record"><div>${esc(app)}</div><strong>${elapsed(seconds)}</strong></div>`).join("") || "<p>No active time.</p>"}</div></div>`;
    if (selected?.op)
      [...$("#view").querySelectorAll("button")]
        .find(
          (b) => b.dataset.op === selected.op && b.dataset.id === selected.id,
        )
        ?.focus({ preventScroll: true });
  } catch (error) {
    if (page === "activity") {
      if ($("#activity")) $("#activity").textContent = "Activity unavailable.";
      toast(String(error));
    }
  }
}
setInterval(() => {
  if (page === "activity" && !document.hidden && !dialog.open && !busy)
    refreshActivity();
}, 10000);
setInterval(() => {
  if (page === "calendar" && !document.hidden && !dialog.open && !busy)
    refreshCalendar();
}, 30000);
setInterval(() => {
  if (page === "health" && !document.hidden && !dialog.open && !busy)
    refreshHealth();
}, 15000);
async function capture(action) {
  busy = true;
  try {
    await refreshActivity(action);
  } finally {
    busy = false;
  }
}

let healthData = null,
  healthRequest = 0,
  showMobileKey = false;
const mealPhotoCache = new Map();

function health() {
  return healthData ? renderHealth() : '<p id="health">Loading sleep and meal log…</p>';
}

function formatIsoTime(iso) {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return esc(iso);
  return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

function formatIsoDayTime(iso) {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return esc(iso);
  return d.toLocaleString([], {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function formatSleepDuration(minutes) {
  const m = Math.max(0, Math.round(Number(minutes) || 0));
  const h = Math.floor(m / 60);
  const rem = m % 60;
  return h ? `${h}h ${rem}m` : `${rem}m`;
}

function renderHealth() {
  const data = healthData;
  if (!data) return '<p id="health">Loading sleep and meal log…</p>';
  const sched = data.sleep_schedule || {};
  const today = data.today_nutrition || {};
  const modeLabel = {
    passive: "Passive",
    audio_breathing: "Breathing",
    manual: "Manual",
  };
  const sleepRows = (data.sleep_sessions || [])
    .map((s) => {
      const bpm =
        s.avg_breathing_bpm != null
          ? `${Number(s.avg_breathing_bpm).toFixed(1)} bpm`
          : "";
      const reg =
        s.breathing_regularity != null
          ? `${Math.round(Number(s.breathing_regularity) * 100)}% steady`
          : "";
      const pauses = s.pause_event_count
        ? `${s.pause_event_count} pause${s.pause_event_count === 1 ? "" : "s"}`
        : "";
      const meta = [
        modeLabel[s.mode] || s.mode,
        bpm,
        reg,
        pauses,
        s.disturbance_count ? `${s.disturbance_count} noise` : "",
      ]
        .filter(Boolean)
        .join(" · ");
      return `<div class="sleep-row">
        <div>
          <strong>${esc(formatIsoDayTime(s.started_at))} → ${esc(formatIsoTime(s.ended_at))}</strong>
          <small>${esc(meta)}${s.notes ? " · " + esc(s.notes) : ""}</small>
        </div>
        <div class="inline">
          <strong>${esc(formatSleepDuration(s.duration_minutes))}</strong>
          ${btn("health-delete-sleep", icon("trash-2", 15), "icon", s.id, "Delete sleep session")}
        </div>
      </div>`;
    })
    .join("");

  const mealRows = (data.meals || [])
    .map((m) => {
      const thumbSrc = isTauri()
        ? mealPhotoCache.get(m.id) || ""
        : `/api/meal-photo/${m.id}`;
      const statusLabel =
        m.status === "analyzed"
          ? "Analyzed"
          : m.status === "failed"
            ? "Failed"
            : "Pending";
      const macros =
        m.calories_kcal != null
          ? `<div class="macro-row">
              <span><strong>${m.calories_kcal}</strong> kcal</span>
              <span>P ${Number(m.protein_g || 0).toFixed(1)}g</span>
              <span>C ${Number(m.carbs_g || 0).toFixed(1)}g</span>
              <span>F ${Number(m.fat_g || 0).toFixed(1)}g</span>
              ${m.fiber_g != null ? `<span>Fiber ${Number(m.fiber_g).toFixed(1)}g</span>` : ""}
            </div>`
          : "";
      const itemList = Array.isArray(m.items) && m.items.length
        ? `<small>${m.items.map((it) => esc(`${it.name}${it.portion ? ` (${it.portion})` : ""}`)).join(" · ")}</small>`
        : "";
      return `<article class="panel meal-card">
        <div class="meal-thumb-wrap">${
          thumbSrc
            ? `<img class="meal-thumb" src="${esc(thumbSrc)}" alt="Meal photo" loading="lazy">`
            : `<div class="meal-thumb meal-thumb-empty" data-meal-thumb="${m.id}">${icon("utensils", 20)}</div>`
        }</div>
        <div class="meal-body">
          <div class="between">
            <strong>${esc(m.summary || m.note || "Meal entry")}</strong>
            <span class="status-pill status-${esc(m.status)}">${statusLabel}</span>
          </div>
          <small>${esc(formatIsoDayTime(m.eaten_at))}${m.note && m.summary ? " · " + esc(m.note) : ""}${m.provider ? " · " + esc(m.provider) : ""}</small>
          ${macros}
          ${itemList}
          ${m.error ? `<small class="warning">${esc(m.error)}</small>` : ""}
          <div class="buttons">
            ${btn("health-reanalyze", icon("refresh-cw", 14) + (m.status === "analyzed" ? " Re-analyze" : " Analyze"), "chip", m.id)}
            ${btn("health-delete-meal", icon("trash-2", 14) + " Delete", "chip", m.id)}
          </div>
        </div>
      </article>`;
    })
    .join("");

  return (
    title(
      "Sleep & Meals",
      data.vision_provider
        ? `Vision analyzer · ${data.vision_provider}`
        : "Vision analyzer not configured · photos stored locally as pending",
      btn("health-refresh", icon("refresh-cw", 16) + " Refresh", "secondary"),
    ) +
    `<div class="stats">
      <section class="panel"><small>Estimated bedtime</small><h2>${esc(sched.typical_bedtime || "—")}</h2><small>${sched.sample_count ? `${sched.sample_count} nights (14d)` : "No nights logged yet"}</small></section>
      <section class="panel"><small>Estimated wake</small><h2>${esc(sched.typical_wake_time || "—")}</h2><small>${sched.avg_duration_minutes ? `Avg ${formatSleepDuration(sched.avg_duration_minutes)}` : "Passive + opt-in mic"}</small></section>
      <section class="panel"><small>Today's nutrition</small><h2>${today.calories_kcal || 0} kcal</h2><small>${today.meal_count || 0} meal${today.meal_count === 1 ? "" : "s"} · P ${today.protein_g || 0}g · C ${today.carbs_g || 0}g · F ${today.fat_g || 0}g</small></section>
    </div>
    <div class="health-grid">
      <section class="panel">
        <div class="between"><h3>${icon("moon", 17)} Sleep schedule &amp; breathing</h3><small>${sched.avg_breathing_bpm != null ? `Avg ${sched.avg_breathing_bpm} bpm` : "On-device audio only"}</small></div>
        ${sleepRows || '<p class="empty">No sleep sessions synced from Android yet.</p>'}
      </section>
      <section class="panel">
        <div class="between"><h3>${icon("smartphone", 17)} Android pairing</h3><small>${esc(data.mobile_lan_url || "")}</small></div>
        <p>On the same Wi-Fi, open Gotham on Android → <strong>Server</strong> → <strong>Scan QR Code</strong>.</p>
        ${
          data.mobile_pair_qr_svg
            ? `<div class="qr-frame" aria-label="Android pairing QR code">${data.mobile_pair_qr_svg}</div>`
            : ""
        }
        ${
          data.mobile_key
            ? `<div class="buttons">
                ${btn("health-toggle-key", showMobileKey ? "Hide mobile key" : "Show mobile key", "chip")}
                ${btn("health-copy-key", icon("copy", 14) + " Copy key", "chip")}
              </div>
              ${showMobileKey ? `<p class="key-box"><code>${esc(data.mobile_key)}</code><br><small>${esc(data.mobile_key_path || "~/.gotham/mobile.key")}</small></p>` : ""}`
            : ""
        }
      </section>
    </div>
    <h3 class="spaced">${icon("utensils", 17)} Logged meals</h3>
    <div class="meal-list">${mealRows || '<p class="empty">No meals logged yet. Capture or pick a meal photo in the Android app.</p>'}</div>`
  );
}

async function refreshHealth(payload = { op: "read" }) {
  const request = ++healthRequest;
  try {
    const data = await api("health", payload);
    if (page !== "health" || request !== healthRequest) return;
    healthData = data;
    $("#view").innerHTML = renderHealth();
    if (isTauri()) {
      for (const m of data.meals || []) {
        if (!mealPhotoCache.has(m.id)) {
          invoke("meal_photo", { id: m.id })
            .then((res) => {
              if (res?.data_url) {
                mealPhotoCache.set(m.id, res.data_url);
                if (page === "health") $("#view").innerHTML = renderHealth();
              }
            })
            .catch(() => {});
        }
      }
    }
  } catch (error) {
    if (page === "health") {
      if ($("#health")) $("#health").textContent = "Health log unavailable.";
      toast(String(error.message || error));
    }
  }
}

let intelQuery = "",
  intelSource = "",
  intelSearchRequest = 0;

function intelTime(seconds) {
  const date = new Date(seconds * 1000);
  return Number.isNaN(date.getTime()) ? "—" : formatIsoDayTime(date);
}
const intelSnippet = (text, max) =>
  text.length > max ? text.slice(0, max).trimEnd() + "…" : text;

function intelDecision(decision, pending) {
  const { action_type, rationale, autonomy_tier, actor, args, status, undo, id, result } =
    decision;
  const buttons = pending
    ? btn("intel-approve", "Approve", "primary", id) +
      btn("intel-reject", "Reject", "secondary", id)
    : status === "executed" && undo != null
      ? btn("intel-undo", "Undo", "secondary", id)
      : "";
  return `<article class="record">
    <div><strong>${esc(action_type.replaceAll("_", " "))}</strong>
    <small>${pending ? `Tier ${esc(autonomy_tier)} · ${esc(actor)}` : badge(status)}</small>
    <p>${esc(rationale)}</p>
    ${pending ? `<small><code>${esc(intelSnippet(JSON.stringify(args ?? {}), 240))}</code></small>` : ""}
    ${status === "failed" && result?.error ? `<small>${esc(result.error)}</small>` : ""}</div>
    ${buttons ? `<div class="buttons">${buttons}</div>` : ""}
  </article>`;
}

function inbox(data) {
  if (!data)
    return title("Inbox", "") + '<p id="intel-loading" role="status">Loading Inbox…</p>';
  const { stats, proposed, recent_decisions, commitments, reports } = data;
  const total = stats.total_events ?? stats.total;
  const sources = [...new Set(stats.counts.map(({ source }) => source))];
  const lastSync = Math.max(0, ...stats.sync_state.map(({ last_synced_at }) => last_synced_at));
  const brief = reports.find(({ kind }) => kind === "brief");
  const recent = recent_decisions.filter(({ status }) => status !== "proposed");
  const metric = (label, value) =>
    `<section class="panel"><small>${label}</small><h2>${esc(value)}</h2></section>`;
  const empty = (message) => `<p class="empty">${message}</p>`;
  return (
    title(
      "Inbox",
      `${total} events · ${sources.length} sources · ${lastSync ? "Last sync " + intelTime(lastSync) : "Never synced"}`,
      `<div class="buttons">${btn("intel-sync", "Sync sources", "secondary")}${btn("intel-brief", "Generate brief", "primary")}</div>`,
    ) +
    `<div class="stats">
      ${metric("Pending approvals", proposed.length)}
      ${metric("Bucket events", total)}
      ${metric("Open commitments", commitments.length)}
    </div>
    <div class="intel-sections">
      <section class="panel"><h3>Pending tier 2 approvals</h3>
        <div>${proposed.map((decision) => intelDecision(decision, true)).join("") || empty("No pending approvals.")}</div>
      </section>
      <section class="panel"><h3>Recent decisions &amp; audit</h3>
        <div>${recent.map((decision) => intelDecision(decision, false)).join("") || empty("No resolved decisions yet.")}</div>
      </section>
      <section class="panel"><h3>Search bucket</h3>
        <form class="tools" id="intel-search">
          <label class="search">${icon("search", 17)}<input id="intel-query" name="query" type="search" value="${esc(intelQuery)}" placeholder="Search events" aria-label="Search events"></label>
          <select name="source" aria-label="Event source"><option value="">All sources</option>${sources.map((source) => `<option value="${esc(source)}" ${source === intelSource ? "selected" : ""}>${esc(source)}</option>`).join("")}</select>
          <button type="submit" class="secondary">Search</button>
        </form>
        <div id="intel-results" aria-live="polite"></div>
      </section>
      <section class="panel"><h3>Open commitments &amp; latest brief</h3>
        <div>${commitments.map((commitment) => `<article class="record"><div>
          <strong>${esc(commitment.statement)}</strong>
          <small>${[commitment.counterparty_name, commitment.project_name, commitment.due_at == null ? "" : "Due " + intelTime(commitment.due_at)].filter(Boolean).map(esc).join(" · ")}</small>
          </div>${btn("intel-done", "Done", "secondary", commitment.id, "Mark " + commitment.statement + " done")}</article>`).join("") || empty("No open commitments.")}</div>
        ${brief ? `<div><h4>${esc(brief.title)}</h4><p class="intel-brief">${esc(brief.summary_md.replace(/^# .*\n+/, "").replace(/^## /gm, "").replace(/^- /gm, "• "))}</p></div>` : empty("No brief generated yet.")}
      </section>
    </div>`
  );
}

async function refreshInbox() {
  const loading = $("#intel-loading");
  try {
    const data = await api("intel", { op: "overview" });
    if (!loading.isConnected) return;
    $("#view").innerHTML = inbox(data);
    searchBucket($("#intel-search"));
  } catch (error) {
    if (loading.isConnected) loading.textContent = error.message;
  }
}

async function searchBucket(form) {
  const target = $("#intel-results");
  const request = ++intelSearchRequest;
  const fields = new FormData(form);
  intelQuery = fields.get("query").trim();
  intelSource = fields.get("source");
  target.textContent = "Searching…";
  try {
    const { events } = await api("intel", {
      op: "search",
      query: intelQuery || null,
      source: intelSource || null,
      limit: 30,
    });
    if (request !== intelSearchRequest || !target.isConnected) return;
    target.innerHTML = events.map((event) => `<article class="record"><div>
      <small>${esc(event.source)} · ${esc(event.kind)} · ${esc(intelTime(event.occurred_at))}</small>
      <strong>${esc(event.title || event.kind)}</strong>
      ${event.body ? `<p>${esc(intelSnippet(event.body, 240))}</p>` : ""}
    </div></article>`).join("") || '<p class="empty">No matching events.</p>';
  } catch (error) {
    if (request === intelSearchRequest && target.isConnected)
      target.textContent = error.message;
  }
}

async function updateInbox(button, input, message) {
  busy = true;
  button.disabled = true;
  try {
    const result = await api("intel", input);
    if (result.status === "executed" || result.status === "undone") {
      try {
        state = await api("plan", { op: "read" });
      } catch {
        message += ". Could not refresh the plan.";
      }
    }
    if (result.status === "failed") message = result.result?.error || "Decision failed.";
    const failedSources = result.sync
      ?.filter(({ error }) => error)
      .map(({ source }) => source);
    if (failedSources?.length) message = "Could not sync " + failedSources.join(", ");
    toast(message);
  } catch (error) {
    toast(error.message);
  } finally {
    busy = false;
    render();
  }
}

function review() {
  const w = state.week,
    r = state.reviews.find((s) => s.week === w),
    progress = state.progress.find((s) => s.week === w);
  const metric = (label, value, extra) =>
    `<section class="panel"><small>${label}</small><h2>${value}</h2><small>${extra}</small></section>`;
  return (
    title("Weekly review", "Week of " + date(w)) +
    `<div class="stats">${metric("Tasks completed", state.tasks.filter((t) => t.done >= w).length, "Across all projects")}
 ${metric("Projects moving", progress ? progress.moving + " / " + progress.active : "—", "With weekly outcomes")}
 ${metric("Helpful advice", r?.reviewed ? r.helpful + " / " + r.reviewed : "—", "Rated suggestions")}</div>
 <h3>What could change</h3>${state.proposals.map((p) => `<p>${esc(p.experiment)} Reported on ${p.days_reported} days.</p>`).join("") || '<p class="empty">Report the same issue on two different days this week to see a proposed adjustment.</p>'}
 <div class="between"><h3>Project outcomes</h3>${btn("page", "Manage projects " + icon("arrow-right", 14), "link", "projects")}</div>
 ${state.projects.map((p) => `<button class="reviewline" data-op="project" data-id="${esc(p.name)}">${badge(p.name)}<span>${esc(p.outcome || "Set an outcome")}</span><small>${p.paused ? "Paused" : p.status || "Not set"}</small>${icon("chevron-right", 16)}</button>`).join("")}
 <h3 class="spaced">Recent feedback</h3>${state.reviews.map((s) => `<p>Week of ${date(s.week)} · ${s.helpful} helpful · ${s.unhelpful} unhelpful · ${s.reviewed} rated</p>`).join("") || '<p class="empty">Rate the next recommendation to start your history.</p>'}`
  );
}

function library() {
  const sources = [
    "Git",
    "GitHub",
    "Codex",
    "T3 Code",
    "OpenCode",
    "Claude Code",
  ];
  return (
    title(
      "Library",
      "",
      btn("reload", icon("refresh-cw", 16) + " Refresh", "secondary"),
    ) +
    `<div class="tools">${search()}<select id="source" aria-label="Source"><option value="">All sources</option>${opts(sources, source)}</select>
 ${btn("github", icon("git-branch", 16) + (github ? " Refresh GitHub" : " Load GitHub"), "secondary")}</div>
 ${missing.length ? `<p>Unavailable locally · ${esc(missing.join(", "))}</p>` : ""}<div id="results"></div>`
  );
}
async function loadLibrary(remote = false) {
  const button = $(remote ? '[data-op="github"]' : '[data-op="reload"]');
  if (button) {
    button.disabled = true;
    button.textContent = "Loading…";
  }
  try {
    const result = await api(remote ? "github" : "library");
    items = [
      ...items.filter((i) => (i.source === "GitHub") !== remote),
      ...result.items,
    ].sort((a, b) => (b.day || "").localeCompare(a.day || ""));
    if (remote) {
      github = true;
      source = "GitHub";
      query = "";
    } else {
      loaded = true;
      missing = result.missing;
    }
    if (page === "library") {
      $("#view").innerHTML = library();
      list();
    }
  } catch (e) {
    if (button) {
      button.disabled = false;
      button.textContent = "Retry";
    }
    toast(e.message);
  }
}
function list() {
  const q = query.toLowerCase(),
    isTasks = page === "tasks";
  const results = isTasks
    ? state.tasks.filter(
        (t) =>
          (!scope || t.project === scope) &&
          {
            Open: !t.done && !t.later,
            Tomorrow: t.later,
            Decisions: t.decision,
            Completed: t.done,
            All: true,
          }[filter] &&
          [t.title, t.notes, t.project, t.source, t.answer]
            .join(" ")
            .toLowerCase()
            .includes(q),
      )
    : items.filter(
        (i) =>
          (!source || i.source === source) &&
          [i.title, i.path, i.branches, i.source]
            .join(" ")
            .toLowerCase()
            .includes(q),
      );
  $("#results").innerHTML =
    (isTasks
      ? ""
      : `<p class="label">${!loaded ? "Reading local sources…" : results.length + " records · Sources may overlap"}</p>`) +
    (results
      .slice(0, limit)
      .map((i) =>
        isTasks
          ? row(i)
          : `<div class="record">${icon(i.source === "Git" ? "folder-git-2" : "book-open", 18)}<div><small>${esc(i.source)} ${esc(i.day)}</small>
 <strong>${esc(i.title || "Untitled")}</strong><small>${esc(i.path)} ${esc(i.branches)}</small></div>${btn("from", icon("list-plus", 19), "icon", items.indexOf(i), "Create task from record")}</div>`,
      )
      .join("") || '<p class="empty">No results.</p>') +
    (results.length > limit ? btn("more", "Show more", "secondary") : "");
}
function modal(title, content, submit, handler, extra = "") {
  dialog.innerHTML = `<form><div class="between"><h3 id="modal-heading">${esc(title)}</h3>${btn("close", icon("x"), "icon", "", "Close")}</div>${content}<div id="error" role="alert"></div><footer>${extra}<button class="primary">${submit}</button></footer></form>`;
  dialog.querySelector("form").onsubmit = async (e) => {
    e.preventDefault();
    try {
      await handler(Object.fromEntries(new FormData(e.target)));
    } catch (err) {
      $("#error").textContent = err.message;
    }
  };
  if (!dialog.open) dialog.showModal();
}
const projectSelect = (name) =>
  `<label>Project<select name="project">${opts(
    state.projects.map((p) => p.name),
    name,
  )}</select></label>`;
function edit(t = {}) {
  modal(
    t.id ? "Edit task" : "New task",
    `<label>Task<input autofocus name="title" required maxlength="300" value="${esc(t.title)}" placeholder="What needs doing?"></label>
 ${projectSelect(t.project || scope || "Personal")}
 <div class="fields"><label>Minutes<input name="minutes" type="number" min="1" max="1440" required value="${t.minutes || 30}"></label>
 <label>Due date<input name="due" type="date" value="${esc(t.due)}"></label></div>
 <label>Notes<textarea name="notes" rows="4" maxlength="12000">${esc(t.notes)}</textarea></label>
 ${t.done ? "" : `<label class="inline"><input name="decision" type="checkbox" ${t.decision ? "checked" : ""}> This needs a decision</label>`}
 ${t.answer ? `<p>Last decision · ${esc(t.answer)}</p>` : ""}
 <label class="inline"><input name="priority" type="checkbox" ${t.priority ? "checked" : ""}> Priority</label>
 <small>${esc(t.source || "Local")} · Changes stay in Gotham.</small>`,
    t.id ? "Save task" : "Add task",
    async (data) => {
      if (!data.title.trim()) throw Error("Enter a title.");
      await send(
        {
          op: "save",
          task: {
            ...data,
            id: t.id,
            source: t.source,
            minutes: Number(data.minutes),
            priority: !!data.priority,
            decision: !!data.decision,
            due: data.due || null,
          },
        },
        t.id ? "Task saved" : "Task added",
      );
    },
    t.id ? btn("delete", "Delete", "danger", t.id) : "",
  );
}
function projectModal(p = {}) {
  modal(
    p.name ? "Edit project" : "New project",
    `<label>Name<input name="name" required maxlength="70" ${p.name ? "readonly" : ""} value="${esc(p.name)}"></label>
 <label>Outcome for the week of ${date(state.week)}<input name="outcome" value="${esc(p.outcome)}" placeholder="What would count as progress?"></label>
 <label>Progress<select name="status">${opts(["unknown", "stalled", "advanced", "reached"], p.status)}</select></label>
 <label>Evidence<textarea name="evidence">${esc(p.evidence)}</textarea></label>
 <label class="inline"><input name="paused" type="checkbox" ${p.paused ? "checked" : ""}> Pause recommendations for this project</label>`,
    "Save project",
    (data) => {
      const name = data.name.trim();
      if (
        !p.name &&
        state.projects.some((p) => p.name.toLowerCase() === name.toLowerCase())
      )
        throw Error("Project already exists.");
      if (
        !data.paused &&
        ["advanced", "reached"].includes(data.status) &&
        (!data.evidence.trim() || !data.outcome.trim())
      )
        throw Error("Record the outcome and evidence first.");
      return send(
        { op: "project", ...data, name, paused: !!data.paused },
        "Project saved",
      );
    },
  );
}
function importModal() {
  modal(
    "Import Google Tasks",
    `<p>Choose a Tasks JSON export. Open tasks are copied into Gotham once. Completed and deleted tasks are skipped.</p>
 <label>JSON file<input required name="file" type="file" accept=".json,application/json"></label>
 ${projectSelect(scope || "Personal")}<small>The project applies to all imported tasks. Google stays unchanged.</small>`,
    "Import",
    async (data) => {
      const parsed = JSON.parse(await data.file.text());
      const lists = Array.isArray(parsed) ? parsed : parsed.items;
      if (!Array.isArray(lists))
        throw Error("Expected a task list or Tasks export.");
      let tasks = [];
      function add(t, list) {
        if (
          t.status === "completed" ||
          t.deleted ||
          t.completed ||
          !t.title?.trim()
        )
          return;
        if (!t.id) throw Error("A task is missing its Google ID.");
        tasks.push({
          title: t.title.slice(0, 300),
          external_id: "google/" + t.id,
          project: data.project,
          notes: [t.notes, list && "List · " + list].filter(Boolean).join("\n"),
          minutes: 30,
          due: t.due?.slice(0, 10) || null,
        });
      }
      for (const item of lists) {
        if (Array.isArray(item.items)) {
          for (const task of item.items) add(task, item.title);
        } else if (item.kind !== "tasks#taskList") add(item);
      }
      if (!tasks.length) throw Error("No open tasks found.");
      await send({ op: "import", tasks });
    },
  );
}
function tick() {
  const t = state?.tasks.find((t) => t.started);
  if (t && $("#timer")) {
    let s = Math.max(0, Math.floor(Date.now() / 1000) - t.started);
    $("#timer").textContent =
      Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
  }
}
document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-op]");
  if (!b || busy) return;
  const { op, id: key } = b.dataset,
    id = Number(key),
    t = state?.tasks.find((t) => t.id === id);
  switch (op) {
    case "search":
      searchTasks();
      break;
    case "intel-sync":
      updateInbox(b, { op: "sync" }, "Sources synced");
      break;
    case "intel-brief":
      updateInbox(b, { op: "brief" }, "Brief generated");
      break;
    case "intel-approve":
      updateInbox(b, { op: "approve_decision", id }, "Decision approved");
      break;
    case "intel-reject":
      updateInbox(b, { op: "reject_decision", id }, "Decision rejected");
      break;
    case "intel-undo":
      updateInbox(b, { op: "undo_decision", id }, "Decision undone");
      break;
    case "intel-done":
      updateInbox(b, { op: "update_commitment", id, status: "done" }, "Commitment completed");
      break;
    case "cal-mode":
      calMode = key === "week" ? "week" : "day";
      calOffset = 0;
      calScrolled = false;
      refreshCalendar();
      break;
    case "cal-nav":
      calOffset = id ? calOffset + id : 0;
      calScrolled = false;
      refreshCalendar();
      break;
    case "cal-pick-day":
      calMode = "day";
      calOffset = id;
      calScrolled = false;
      refreshCalendar();
      break;
    case "cal-cat":
      calCategory = calCategory === key ? "" : key;
      renderCalendar(
        $("#cal-grid") && calScrolled ? $("#cal-grid").scrollTop : null,
      );
      break;
    case "cal-new":
      calendarEntryModal({
        category: calCategory && calCategory !== "unknown" ? calCategory : "personal",
      });
      break;
    case "cal-slot": {
      const [dayIdxStr, hourStr] = key.split(":");
      const dayRange = calData?.timelines[Number(dayIdxStr)];
      if (dayRange) {
        const start_ts = dayRange.day + Number(hourStr) * 3600;
        calendarEntryModal({
          start_ts,
          end_ts: start_ts + 3600,
          category:
            calCategory && calCategory !== "unknown" ? calCategory : "personal",
        });
      }
      break;
    }
    case "cal-block":
      openCalendarBlock(calBlocks[id]);
      break;
    case "cal-sleep-import":
      sleepImportModal();
      break;
    case "cal-delete":
      modal(
        "Delete this activity?",
        "<p>Remove this logged interval from your calendar. The underlying time will be marked Unknown unless covered by another source.</p>",
        "Delete",
        async () => {
          await api("calendar", { op: "delete", id });
          dialog.close();
          toast("Activity deleted");
          await refreshCalendar();
        },
      );
      break;
    case "health-refresh":
      refreshHealth();
      break;
    case "health-reanalyze":
      refreshHealth({ op: "reanalyze_meal", id }).then(() =>
        toast(
          healthData?.vision_provider
            ? "Analysis requested"
            : "No vision provider configured on server",
        ),
      );
      break;
    case "health-delete-meal":
      modal(
        "Delete this meal entry?",
        "<p>Remove this meal log and its stored photo from Gotham.</p>",
        "Delete",
        async () => {
          dialog.close();
          mealPhotoCache.delete(id);
          await refreshHealth({ op: "delete_meal", id });
          toast("Meal deleted");
        },
      );
      break;
    case "health-delete-sleep":
      modal(
        "Delete this sleep session?",
        "<p>Remove this sleep record from Gotham.</p>",
        "Delete",
        async () => {
          dialog.close();
          await refreshHealth({ op: "delete_sleep", id });
          toast("Sleep session deleted");
        },
      );
      break;
    case "health-toggle-key":
      showMobileKey = !showMobileKey;
      if (page === "health") $("#view").innerHTML = renderHealth();
      break;
    case "health-copy-key":
      if (healthData?.mobile_key && navigator.clipboard) {
        navigator.clipboard
          .writeText(healthData.mobile_key)
          .then(() => toast("Mobile pairing key copied"))
          .catch(() => toast("Could not copy key"));
      }
      break;
    case "day":
      offset = id ? Math.max(-30, Math.min(0, offset + id)) : 0;
      limit = 60;
      refreshActivity();
      break;
    case "accessibility":
      invoke("accessibility_settings").catch((error) => toast(String(error)));
      break;
    case "capture":
      if (key === "more") {
        limit += 60;
        refreshActivity();
      } else if (key === "clear" || key === "titles-on") {
        const clear = key === "clear";
        modal(
          clear ? "Clear all activity?" : "Record window titles?",
          clear
            ? "<p>Delete the entire local activity history. Capture settings stay unchanged.</p>"
            : "<p>Titles can include private document names, messages and browser pages. Gotham stores them in local SQLite until you clear activity history. Accessibility permission is required.</p>",
          clear ? "Clear history" : "Enable titles",
          async () => {
            dialog.close();
            await capture(key);
          },
        );
      } else capture(key);
      break;
    case "page":
      go(key);
      break;
    case "scope":
      go("tasks", key);
      break;
    case "close":
      dialog.close();
      break;
    case "new":
      edit({ project: key });
      break;
    case "edit":
      edit(t);
      break;
    case "project":
      projectModal(project(key));
      break;
    case "import":
      importModal();
      break;
    case "from": {
      const item = items[id];
      const match = state.projects.find((p) =>
        (item.path + " " + item.title)
          .toLowerCase()
          .includes(p.name.toLowerCase()),
      );
      edit({
        title: item.title?.slice(0, 300),
        notes: [item.path, item.branches].filter(Boolean).join("\n"),
        source: item.source,
        project: match?.name,
      });
      break;
    }
    case "reload":
    case "github":
      loadLibrary(op === "github");
      break;
    case "more":
      limit += 60;
      list();
      break;
    case "filter":
      filter = key;
      limit = 60;
      render();
      break;
    case "capacity":
      send({ op, minutes: id || null }, "Time preference saved for today");
      break;
    case "helpful":
      send({ op: "rate", id, review: op }, "Thanks for the feedback");
      break;
    case "unhelpful":
      modal(
        "What missed the mark?",
        `<label>Reason<select name="problem"><option value="timing">Bad timing</option><option value="stale_context">Outdated information</option><option value="priority">Wrong priority</option><option value="too_large">Too large</option><option value="repetition">Repetitive</option></select></label>`,
        "Send feedback",
        (data) =>
          send(
            { op: "rate", id, review: op, ...data },
            "Feedback saved to Review",
          ),
      );
      break;
    case "why":
      modal(
        "Why this task?",
        `<p>${esc(t.reason)}</p><p>Focus comes first, then due dates, priorities and available time. Then I favor your own tasks, stalled projects and projects with less recent progress.</p>
 <small>${t.source === "Suggestion" ? "This is a starter suggestion based on your project goals. Edit or delete it at any time." : "Source · " + esc(t.source)}</small>`,
        "Got it",
        () => dialog.close(),
        btn("edit", "Edit task", "secondary", id),
      );
      break;
    case "delete":
      modal(
        "Delete this task?",
        `<p>${esc(t.title)}</p><small>This removes the local task. Existing feedback stays in Review.</small>`,
        "Delete task",
        () => send({ op: "action", id, action: op }, "Task deleted"),
      );
      break;
    case "start":
    case "pause":
    case "later":
    case "done":
    case "restore":
      if (op === "done" && t.decision) {
        modal(
          "Record decision",
          `<p>${esc(t.title)}</p><label>What did you decide and why?<textarea name="answer" required rows="5">${esc(t.answer)}</textarea></label>`,
          "Save decision",
          (data) =>
            send({ op: "decide", id, ...data }, "Decision recorded", id),
        );
        break;
      }
      $("#toast").className = "";
      send(
        { op: "action", id, action: op },
        {
          done: "Task completed",
          later: "Deferred until tomorrow",
          restore: "Task restored",
          pause: "Focus paused",
          start: "Focus started",
        }[op],
        ["done", "later"].includes(op) ? id : "",
      ).then(() => {
        if (op === "start" && !dialog.open) go("now");
      });
  }
});
document.addEventListener("submit", (e) => {
  if (e.target.id !== "intel-search") return;
  e.preventDefault();
  searchBucket(e.target);
});
document.addEventListener("change", (e) => {
  if (e.target.name === "source" && e.target.form?.id === "intel-search")
    e.target.form.requestSubmit();
});
document.addEventListener("input", (e) => {
  if (e.target.id === "query") {
    query = e.target.value;
    limit = 60;
    list();
  }
  if (e.target.id === "source") {
    source = e.target.value;
    limit = 60;
    list();
  }
});
function searchTasks() {
  if (!state) return;
  if (page !== "tasks" || scope) go("tasks");
  $("#query").focus();
}
const rail = $("#rail");
const toggle = $("#toggle");
const sidebar = $("#sidebar");
const narrow = matchMedia("(max-width: 900px)");
let pinned = false;

function showSidebar(open) {
  if (!open && sidebar.contains(document.activeElement)) toggle.focus();
  $("main").inert = narrow.matches && pinned;
  sidebar.hidden = !open;
  toggle.setAttribute("aria-expanded", String(open));
  document.body.classList.toggle("menu", pinned);
}

function toggleSidebar() {
  pinned = !pinned;
  showSidebar(pinned);
}

function dismissSidebar() {
  if (narrow.matches) pinned = false;
  showSidebar(pinned);
}

toggle.addEventListener("click", toggleSidebar);
$("#shade").addEventListener("click", dismissSidebar);
narrow.addEventListener("change", () => {
  pinned = false;
  showSidebar(false);
});
rail.addEventListener("pointerenter", (e) => {
  if (e.pointerType === "mouse" && !dialog.open) showSidebar(true);
});
rail.addEventListener("pointerleave", () => {
  if (!pinned && !sidebar.matches(":focus-within")) showSidebar(false);
});
rail.addEventListener("focusout", (e) => {
  if (!pinned && !rail.contains(e.relatedTarget) && !rail.matches(":hover"))
    showSidebar(false);
});
document.addEventListener("keydown", (e) => {
  if (dialog.open) return;
  if (e.key === "Escape") dismissSidebar();
  if (e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && e.key === "b") {
    e.preventDefault();
    if (!e.repeat) toggleSidebar();
  }
  if ((e.metaKey || e.ctrlKey) && e.key === "k") {
    e.preventDefault();
    searchTasks();
  }
});
setInterval(tick, 1000);
setInterval(() => {
  if (
    !dialog.open &&
    !document.hidden &&
    state?.day !== new Date().toLocaleDateString("sv-SE")
  )
    send();
}, 30000);
send();
