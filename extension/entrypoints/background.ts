import { defineBackground } from "wxt/utils/define-background";
import { sampleHost, send, settings } from "../bridge";

export default defineBackground(() => {
  async function schedule() {
    if ((await settings())?.tracking) {
      if (!(await chrome.alarms.get("site")))
        await chrome.alarms.create("site", { periodInMinutes: 1 });
    } else await chrome.alarms.clear("site");
  }
  chrome.runtime.onStartup.addListener(schedule);
  chrome.runtime.onInstalled.addListener(schedule);
  chrome.storage.onChanged.addListener((changes, area) => {
    if (area === "local" && changes.connection) void schedule();
  });
  chrome.permissions.onRemoved.addListener(async (removed) => {
    if (!removed.permissions?.some((p) => p === "tabs" || p === "idle")) return;
    const connection = await settings();
    if (connection?.tracking)
      await chrome.storage.local.set({
        connection: { ...connection, tracking: false },
      });
  });

  async function sample() {
    if (!(await chrome.permissions.contains({ permissions: ["tabs", "idle"] })))
      return;
    if ((await chrome.idle.queryState(120)) !== "active") return;
    const window = await chrome.windows.getLastFocused();
    if (!window.focused || window.incognito || window.type !== "normal") return;
    const config = await settings();
    if (!config?.tracking) return;
    const [tab] = await chrome.tabs.query({
      active: true,
      windowId: window.id,
    });
    const host = sampleHost(tab?.url, config.excluded);
    if (host) await send(config, { op: "sample", host });
  }
  chrome.alarms.onAlarm.addListener((alarm) => {
    if (alarm.name === "site")
      void sample().catch(() => console.warn("Skipped site sample"));
  });
});
