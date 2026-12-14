import { invoke } from "@tauri-apps/api/core";
import { dayBounds, totals, elapsed } from "./activity";
import { api } from "./api";
import { colors, pages } from "./navigation";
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
  limit = 60;
const project = (name) => state.projects.find((p) => p.name === name);
const dot = (name) =>
  `<i style="--dot:${colors[Math.max(0, state.projects.indexOf(project(name))) % colors.length]}"></i>`;
const badge = (name) => `<span class="badge">${dot(name)}${esc(name)}</span>`;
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
  document.body.classList.remove("menu");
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
  $("#view").innerHTML = { now, tasks, projects, library, review, activity }[
    page
  ]();
  if (page === "activity") refreshActivity();
  if (page === "now" && $("#landscape")) landscape();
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
    return `<p>Would you like to adjust this step or choose another?</p><div class="buttons">${btn("edit", "Adjust task", "chip", t.id)}${btn("page", "Choose another", "chip", "tasks")}</div>`;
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
  const [t, ...rest] = openTasks(),
    hour = new Date().getHours();
  const rating = state.ratings.find(
    (x) => x.id === state.day + "/" + t?.id,
  )?.review;
  const cap = state.plan.checked === state.day ? state.plan.capacity : null;
  const over = t && cap && t.minutes > cap;
  const completed = state.tasks.filter((t) =>
    t.done?.startsWith(state.day),
  ).length;
  const backlog = state.tasks.filter((t) => !t.done && t.later).length;
  return `<div class="heading"><div><p>${date(state.day, { weekday: "long", month: "long", day: "numeric" })}</p><h1>Good ${hour < 12 ? "morning" : hour < 18 ? "afternoon" : "evening"}, Oscar</h1></div></div>
 <section class="hero"><canvas id="landscape" width="1300" height="620" aria-hidden="true"></canvas>
 <div class="copy">
 <div class="meta">${icon(t?.started ? "focus" : "sparkles", 17)} ${t?.started ? "In focus" : t?.decision ? "Decision needed" : "Up next"}</div>
 ${
   t
     ? `<h2>${esc(t.title)}</h2>
 <div class="inline">${badge(t.project)} ${duration(t)} ${due(t)} ${t.source === "Suggestion" ? "Suggested" : ""} ${t.started ? '<b id="timer"></b>' : ""}</div>
 <p>${esc(t.notes || t.reason)}</p>
 ${over && !t.started ? '<p class="warning">Longer than your time window. Consider a smaller step.</p>' : ""}
 <div class="buttons">${btn(t.started || t.decision ? "done" : "start", icon(t.started || t.decision ? "check" : "play", 16) + (t.decision ? "Decide" : t.started ? "Complete" : "Start focus"), "primary", t.id)}
 ${btn(t.started ? "pause" : "later", icon(t.started ? "pause" : "calendar-clock", 16) + (t.started ? "Pause" : "Tomorrow"), "secondary", t.id)}
 ${btn("edit", icon("ellipsis", 20), "icon", t.id, "Edit task")}</div>`
     : `<h2>You’re caught up</h2><p>${backlog ? `${backlog} deferred until tomorrow.` : "Add a new task or check in on your projects."}</p>${btn("new", "Add task", "primary")}`
 }
 </div></section>
 ${t ? `<div class="reason">${btn("why", "Why this task? " + icon("chevron-down", 14), "link", t.id)}<div class="inline">${rating ? "Feedback saved" : "Useful?"} ${btn("helpful", icon("thumbs-up", 15), "icon " + (rating === "helpful" ? "on" : ""), t.id, "Helpful")}${btn("unhelpful", icon("thumbs-down", 15), "icon " + (rating === "unhelpful" ? "on" : ""), t.id, "Not helpful")}</div></div>` : ""}
 <div class="split"><div><div class="between"><h3>On deck</h3>${btn("page", "All tasks " + icon("arrow-right", 14), "link", "tasks")}</div>
 ${rest.slice(0, 4).map(row).join("") || '<p class="empty">No other tasks ready.</p>'}</div>
 <div class="checkin"><h3>${icon("sun-medium", 20)} Daily check-in</h3>
 <p>How much time do you have for your next task?</p>
 <div class="buttons">${[15, 30, 60, null].map((m) => btn("capacity", m ? m + " min" : "Flexible", "chip " + (state.plan.checked === state.day && m === cap ? "chosen" : ""), m ?? 0)).join("")}</div>
 ${followUp(t, rating)}<div class="summary">${icon("check-check", 17)} ${completed} completed today</div></div></div>`;
}
function title(name, sub, action = "") {
  return `<div class="heading"><div><h1>${esc(name)}</h1><p>${esc(sub)}</p></div>${action}</div>`;
}
const search = () =>
  `<label class="search">${icon("search", 17)}<input id="query" type="search" value="${esc(query)}" placeholder="Search ${page === "tasks" ? "tasks" : "the library"}" aria-label="Search"></label>`;
function tasks() {
  return (
    title(
      scope || "Tasks",
      scope ? "Tasks in this project" : "Your commitments and suggestions",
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
function projects() {
  return (
    title(
      "Projects",
      "Set a weekly outcome and record evidence as you go.",
      btn("project", icon("plus", 16) + " New project", "secondary"),
    ) +
    `<div class="cards">${state.projects
      .map((p) => {
        const group = state.tasks.filter((t) => t.project === p.name);
        return `<section class="panel"><div class="between"><h3>${dot(p.name)}${esc(p.name)}</h3>${btn("project", icon("pencil", 16), "icon", p.name, "Edit " + p.name)}</div>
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
            ? "Recording on this Mac · 30-day local history"
            : "Capture paused · 30-day local history",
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
async function capture(action) {
  busy = true;
  try {
    await refreshActivity(action);
  } finally {
    busy = false;
  }
}

function review() {
  const w = state.week,
    r = state.reviews.find((s) => s.week === w),
    progress = state.progress.find((s) => s.week === w);
  const metric = (label, value, extra) =>
    `<section class="panel"><small>${label}</small><h2>${value}</h2><small>${extra}</small></section>`;
  return (
    title(
      "Weekly review",
      "Week of " + date(w) + " · Based on your recorded activity",
    ) +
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
      "Local checkouts, branches and agent session metadata.",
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
    case "menu":
      document.body.classList.toggle("menu");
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
            : "<p>Titles can include private document names, messages and browser pages. Gotham stores them in local SQLite for up to 30 days. Accessibility permission is required.</p>",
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
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") document.body.classList.remove("menu");
  if ((e.metaKey || e.ctrlKey) && e.key === "k" && !dialog.open) {
    e.preventDefault();
    searchTasks();
  }
});
const darkMode = window.matchMedia("(prefers-color-scheme: dark)");
darkMode.addEventListener("change", () => {
  if ($("#landscape")) landscape();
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

// Keep the same contours when redrawing for a new appearance.
function landscape() {
  const c = $("#landscape").getContext("2d");
  const night = darkMode.matches;
  c.setTransform(2, 0, 0, 2, 0, 0);
  let seed = 381;
  const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const sky = c.createLinearGradient(0, 0, 0, 250);
  sky.addColorStop(0, night ? "#142534" : "#e1e9e1");
  sky.addColorStop(0.58, night ? "#496078" : "#fcf0d7");
  sky.addColorStop(1, night ? "#94897e" : "#eed4ac");
  c.fillStyle = sky;
  c.fillRect(0, 0, 650, 310);
  c.fillStyle = night ? "#f2e7c7" : "#edb36f";
  c.beginPath();
  c.arc(464, 96, 42, 0, Math.PI * 2);
  c.fill();
  function pine(x, y, height) {
    const w = height * 0.19;
    c.beginPath();
    c.moveTo(x, y - height);
    for (let j = 1; j <= 16; j++) {
      let i = j / 16;
      c.lineTo(x + i * w * (rand() * 0.6 + 0.65), y - height * (1 - i));
      c.lineTo(x + i * w * 0.33, y - height * (1 - i + 0.04));
    }
    for (let j = 16; j >= 1; j--) {
      let i = j / 16;
      c.lineTo(x - i * w * (rand() * 0.6 + 0.65), y - height * (1 - i));
      c.lineTo(x - i * w * 0.25, y - height * (1 - i + 0.055));
    }
    c.fill();
  }
  function ridge(color, points, jitter, trees = 0) {
    c.fillStyle = color;
    let line = [],
      noise = 0;
    for (let x = 0; x <= 650; x++) {
      const f = (x / 650) * (points.length - 1),
        k = Math.min(Math.floor(f), points.length - 2);
      noise = 0.85 * noise + (rand() - 0.5) * jitter;
      const y =
        points[k] +
        (f - k) * (points[k + 1] - points[k]) +
        noise +
        Math.sin(x * 0.11) * 2 +
        Math.cos(x * 0.054) * 2;
      line.push(y);
    }
    c.beginPath();
    c.moveTo(0, 310);
    line.forEach((y, x) => c.lineTo(x, y));
    c.lineTo(650, 310);
    c.fill();
    if (trees)
      for (let x = 0; x < 650; x += 1 + Math.floor(rand() * trees * 0.065))
        pine(x, line[x] + 4, 4 + rand() ** 2 * trees);
  }
  ridge(
    night ? "#536b78" : "#d1d6c1",
    [
      170, 146, 153, 132, 126, 104, 121, 96, 118, 144, 122, 127, 99, 106, 82,
      73,
    ],
    3,
  );
  ridge(
    night ? "#415e67" : "#a9bfb1",
    [
      190, 172, 140, 147, 123, 142, 163, 151, 134, 160, 169, 132, 141, 113, 120,
      99,
    ],
    2.7,
  );
  ridge(
    night ? "#324f58" : "#809f93",
    [220, 197, 174, 157, 142, 172, 177, 196, 179, 164, 154, 166, 146, 140, 123],
    2.6,
    6,
  );
  ridge(
    night ? "#233f46" : "#608579",
    [230, 200, 190, 154, 162, 183, 202, 214, 228, 203, 187, 172, 177, 153],
    1.6,
    13,
  );
  ridge(
    night ? "#193438" : "#426c63",
    [273, 254, 232, 248, 240, 254, 257, 231, 211, 213, 181, 170],
    2,
    28,
  );
  ridge(
    night ? "#10282b" : "#224f49",
    [312, 304, 298, 284, 292, 280, 287, 278, 250, 242, 209],
    1.4,
    48,
  );
  for (let i = 0; i < 33; i++) {
    const x = 460 + rand() * 200;
    pine(x, 318, Math.pow((x - 390) / 270, 2) * (50 + rand() * 114));
  }
  c.fillStyle = night ? "#091d20" : "#153e39";
  for (let i = 0; i < 12; i++) {
    const x = 550 + rand() * 110;
    pine(x, 323, 25 + rand() * 120);
  }
  c.strokeStyle = night ? "#a8bbb9" : "#455a50";
  c.lineWidth = 1.35;
  for (const [x, y, w] of [
    [391, 78, 6],
    [405, 67, 5],
    [416, 79, 4],
    [376, 69, 4],
  ]) {
    c.beginPath();
    c.moveTo(x - w, y - 3);
    c.quadraticCurveTo(x - 1, y - 2, x, y + 2);
    c.quadraticCurveTo(x + 2, y - 2, x + w, y - 4);
    c.stroke();
  }
  const img = c.getImageData(0, 0, 1300, 620);
  for (let i = 0; i < img.data.length; i += 4) {
    const n = (rand() - 0.5) * 12;
    for (let j = 0; j < 3; j++) img.data[i + j] += n;
  }
  c.putImageData(img, 0, 0);
}
