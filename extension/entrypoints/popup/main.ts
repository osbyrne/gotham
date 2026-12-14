import {
  AuthError,
  OfflineError,
  discoverPort,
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
let activePort: number | undefined;
let id = crypto.randomUUID();

function report(error: unknown) {
  status.textContent =
    error instanceof Error ? error.message : "Could not connect.";
}

function setView(view: "loading" | "disconnected" | "pair" | "connected") {
  element("disconnected").hidden = view !== "disconnected";
  element("pair").hidden = view !== "pair";
  element("panel").hidden = view !== "connected";
  sites.hidden = view !== "connected" || !config;
  element("disconnect").hidden = view !== "connected";
}

function showCode(code?: string) {
  const codeEl = element("pair-code");
  if (code) {
    codeEl.textContent = code;
    codeEl.hidden = false;
  } else {
    codeEl.textContent = "";
    codeEl.hidden = true;
  }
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
  setView("connected");
}

function controls() {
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

async function openPairingWindow(port: number) {
  const res = (await chrome.runtime.sendMessage({
    type: "start-pairing",
    port,
  })) as { code?: string; error?: string } | undefined;
  if (res?.error) {
    report(new Error(res.error));
    return;
  }
  showCode(res?.code);
}

async function enterPairView(port: number, autoPair: boolean) {
  setView("pair");
  status.textContent = "";
  const pairStatus = (await chrome.runtime.sendMessage({
    type: "pair-status",
  })) as { pairing: { port: number; code: string } | null } | undefined;
  if (pairStatus?.pairing?.port === port) {
    showCode(pairStatus.pairing.code);
    return;
  }
  showCode();
  if (autoPair) {
    await openPairingWindow(port);
  }
}

async function handleBridgeError(error: unknown) {
  if (error instanceof OfflineError) {
    setView("disconnected");
    status.textContent = "";
    return;
  }
  if (error instanceof AuthError) {
    await chrome.storage.local.remove("connection");
    config = undefined;
    const port = activePort ?? (await discoverPort());
    if (!port) {
      setView("disconnected");
      status.textContent = "";
      return;
    }
    activePort = port;
    await enterPairView(port, true);
    return;
  }
  report(error);
}

async function prefillTab() {
  if (field("title").value || field("notes").value) return;
  const [tab] = await chrome.tabs.query({ currentWindow: true, active: true });
  const link = pageLink(tab?.url);
  if (link && !tab.incognito) {
    field("title").value = (tab.title || "").slice(0, 300);
    field("notes").value = link;
  }
}

async function load({ autoPair = true }: { autoPair?: boolean } = {}) {
  await prefillTab();
  setView("loading");
  status.textContent = "Connecting...";
  const port = await discoverPort();
  activePort = port;
  if (!port) {
    setView("disconnected");
    status.textContent = "";
    return;
  }

  config = await settings();
  controls();
  if (config?.key) {
    const candidate =
      config.port === port ? config : { ...config, port };
    try {
      const data = await summary(candidate);
      if (candidate !== config) await persist(candidate);
      status.textContent = "";
      show(data);
      return;
    } catch (error) {
      if (error instanceof OfflineError) {
        setView("disconnected");
        status.textContent = "";
        return;
      }
      if (error instanceof AuthError) {
        await chrome.storage.local.remove("connection");
        config = undefined;
      } else {
        throw error;
      }
    }
  }

  await enterPairView(port, autoPair);
}

chrome.storage.onChanged.addListener((changes, area) => {
  if (area === "local" && changes.connection?.newValue) {
    const next = changes.connection.newValue as Connection;
    config = next;
    activePort = next.port;
    controls();
    void summary(next)
      .then((data) => {
        status.textContent = "";
        show(data);
      })
      .catch(handleBridgeError);
  }
});

element("retry").onclick = () => {
  void load({ autoPair: true }).catch(report);
};

element("open-pair").onclick = () => {
  if (!activePort) {
    void load({ autoPair: true }).catch(report);
    return;
  }
  void openPairingWindow(activePort).catch(report);
};

element("disconnect").onclick = async () => {
  await chrome.storage.local.remove("connection");
  await chrome.permissions.remove(permissions);
  config = undefined;
  await load({ autoPair: false }).catch(report);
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
    await handleBridgeError(error);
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
    await handleBridgeError(error);
  }
};

load({ autoPair: true }).catch(report);
