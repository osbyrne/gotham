import { defineBackground } from "wxt/utils/define-background";
import {
  OfflineError,
  discoverPort,
  pollPairing,
  sampleHost,
  send,
  settings,
  startPairing,
} from "../bridge";

type ActivePairing = {
  windowId: number;
  port: number;
  code: string;
  cancel: () => void;
};

type BgMessage =
  | { type: "pair-status" }
  | { type: "start-pairing"; port: number };

export default defineBackground(() => {
  let activePairing: ActivePairing | null = null;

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

  chrome.windows.onRemoved.addListener((windowId) => {
    if (activePairing?.windowId === windowId) {
      activePairing.cancel();
      activePairing = null;
    }
  });

  async function beginPairing(port: number): Promise<{ code: string }> {
    if (activePairing?.port === port) {
      try {
        await chrome.windows.update(activePairing.windowId, { focused: true });
        return { code: activePairing.code };
      } catch {
        activePairing.cancel();
        activePairing = null;
      }
    } else if (activePairing) {
      activePairing.cancel();
      activePairing = null;
    }

    const session = await startPairing(port);
    const win = await chrome.windows.create({
      url: session.pair_url,
      type: "popup",
      width: 420,
      height: 420,
      focused: true,
    });
    const windowId = win?.id ?? -1;
    let cancelled = false;
    const entry: ActivePairing = {
      windowId,
      port,
      code: session.code,
      cancel: () => {
        cancelled = true;
      },
    };
    activePairing = entry;

    void (async () => {
      const deadline = Date.now() + 180_000;
      while (!cancelled && Date.now() < deadline) {
        await new Promise((resolve) => setTimeout(resolve, 600));
        if (cancelled) break;
        try {
          const result = await pollPairing(
            port,
            session.session_id,
            session.poll_secret,
          );
          if (cancelled) break;
          if (result.status === "approved") {
            const existing = await settings();
            await chrome.storage.local.set({
              connection: {
                port,
                key: result.token,
                tracking: false,
                excluded: existing?.excluded ?? [],
              },
            });
            if (windowId !== -1) {
              setTimeout(() => {
                void chrome.windows.remove(windowId).catch(() => {});
              }, 600);
            }
            break;
          }
        } catch {
          break;
        }
      }
      if (activePairing === entry) {
        activePairing = null;
      }
    })();

    return { code: session.code };
  }

  chrome.runtime.onMessage.addListener(
    (message: BgMessage, _sender, sendResponse) => {
      if (message?.type === "pair-status") {
        sendResponse({
          pairing: activePairing
            ? { port: activePairing.port, code: activePairing.code }
            : null,
        });
        return false;
      }
      if (message?.type === "start-pairing") {
        void beginPairing(message.port)
          .then((result) => sendResponse(result))
          .catch((error: unknown) =>
            sendResponse({
              error:
                error instanceof Error
                  ? error.message
                  : "Could not start pairing.",
            }),
          );
        return true;
      }
      return false;
    },
  );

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
    if (!host) return;
    try {
      await send(config, { op: "sample", host });
    } catch (error) {
      if (!(error instanceof OfflineError)) throw error;
      const nextPort = await discoverPort();
      if (!nextPort || nextPort === config.port) throw error;
      const updated = { ...config, port: nextPort };
      await chrome.storage.local.set({ connection: updated });
      await send(updated, { op: "sample", host });
    }
  }
  chrome.alarms.onAlarm.addListener((alarm) => {
    if (alarm.name === "site")
      void sample().catch(() => console.warn("Skipped site sample"));
  });
});
