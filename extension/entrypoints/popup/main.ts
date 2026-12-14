import {
  pageLink,
  send,
  settings,
  type Connection,
  type Summary,
} from "../../bridge";

const element = (id: string) => document.getElementById(id)!;
const field = (id: string) => element(id) as HTMLInputElement;
const status = element("status");
const sites = element("sites") as HTMLDetailsElement;
const permissions: chrome.permissions.Permissions = {
  permissions: ["tabs", "idle"],
};
let config: Connection | undefined;
let id = crypto.randomUUID();

function report(error: unknown) {
  status.textContent =
    error instanceof Error ? error.message : "Could not connect.";
}
function show(data: Summary) {
  const next = data.next;
  element("next").textContent = next?.title ?? "No active tasks";
  element("meta").textContent = next
    ? `Up next · ${next.project} · ${next.minutes} min`
    : "Today";
  element("reason").textContent = next?.reason ?? "";
  const select = element("project") as HTMLSelectElement;
  const previous = select.value || "Personal";
  select.replaceChildren(
    ...data.projects.map(
      ({ name }) => new Option(name, name, false, name === previous),
    ),
  );
  element("counts").textContent = data.sites.length
    ? "Today by sample count\n" +
      data.sites.map((s) => s.host + " · " + s.samples).join("\n")
    : "No samples today.";
  element("panel").hidden = false;
  element("connection").hidden = true;
}
function controls() {
  sites.hidden = !config;
  element("forget").hidden = !config;
  field("port").value = String(config?.port ?? 4782);
  field("key").value = config?.key ?? "";
  field("excluded").value = config?.excluded.join(", ") ?? "";
  element("toggle").textContent = config?.tracking
    ? "Stop sampling"
    : "Start sampling";
  sites.querySelector("summary")!.textContent =
    "Site activity · " + (config?.tracking ? "on" : "off");
}
async function persist(connection: Connection) {
  await chrome.storage.local.set({ connection });
  config = connection;
  controls();
}
async function summary(connection: Connection): Promise<Summary> {
  return await send(connection, { op: "summary" });
}
async function load() {
  const [tab] = await chrome.tabs.query({ currentWindow: true, active: true });
  const link = pageLink(tab?.url);
  if (link && !tab.incognito) {
    field("title").value = (tab.title || "").slice(0, 300);
    field("notes").value = link;
  }
  config = await settings();
  controls();
  element("connection").hidden = false;
  if (config) show(await summary(config));
}
element("options").onclick = () => {
  const form = element("connection");
  if (!element("next").textContent) return;
  form.hidden = !form.hidden;
  element("panel").hidden = !form.hidden;
  status.textContent = "";
};
element("connection").onsubmit = async (event) => {
  event.preventDefault();
  const port = field("port").valueAsNumber;
  const key = field("key").value.trim();
  const candidate =
    config?.port === port && config.key === key
      ? config
      : { port, key, tracking: false, excluded: [] };
  try {
    const data = await summary(candidate);
    const stop = config?.tracking && !candidate.tracking;
    await persist(candidate);
    if (stop) await chrome.permissions.remove(permissions);
    show(data);
    status.textContent = "Connected on port " + port;
  } catch (error) {
    report(error);
  }
};
element("forget").onclick = async () => {
  await chrome.storage.local.remove("connection");
  await chrome.permissions.remove(permissions);
  location.reload();
};
element("capture").oninput = () => {
  id = crypto.randomUUID();
};
element("capture").onsubmit = async (event) => {
  event.preventDefault();
  if (!config) return;
  const save = field("save");
  save.disabled = true;
  try {
    await send(config, {
      op: "capture",
      id,
      title: field("title").value,
      notes: field("notes").value,
      minutes: field("minutes").valueAsNumber,
      project: field("project").value,
      decision: field("decision").checked,
    });
    status.textContent = "Saved to Gotham.";
    field("title").value = field("notes").value = "";
    field("decision").checked = false;
    id = crypto.randomUUID();
    try {
      show(await summary(config));
    } catch {
      status.textContent = "Saved. Reopen to refresh your plan.";
    }
  } catch (error) {
    report(error);
  } finally {
    save.disabled = false;
  }
};
field("excluded").oninput = () => field("excluded").setCustomValidity("");
field("excluded").onchange = async () => {
  if (!config) return;
  const excluded = field("excluded")
    .value.toLowerCase()
    .split(/[\s,]+/)
    .filter(Boolean);
  if (excluded.some((domain) => !/^[a-z0-9-]+(\.[a-z0-9-]+)*$/.test(domain))) {
    field("excluded").setCustomValidity(
      "Enter domain names without a scheme or path.",
    );
    field("excluded").reportValidity();
    return;
  }
  await persist({ ...config, excluded });
  status.textContent = "Exclusions saved.";
};
element("toggle").onclick = async () => {
  if (!config) return;
  const tracking = !config.tracking;
  if (tracking && !field("excluded").reportValidity()) return;
  if (tracking && !(await chrome.permissions.request(permissions))) return;
  await persist({ ...config, tracking });
  if (!tracking) await chrome.permissions.remove(permissions);
  status.textContent = tracking ? "Sampling started." : "Sampling stopped.";
};
element("clear").onclick = async () => {
  if (!config || !confirm("Erase all browser samples in this workspace?"))
    return;
  try {
    await send(config, { op: "clear" });
    element("counts").textContent = "No samples today.";
  } catch (error) {
    report(error);
  }
};
load().catch(report);
