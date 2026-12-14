export type Connection = {
  port: number;
  key: string;
  tracking: boolean;
  excluded: string[];
};
export type Summary = {
  projects: { name: string }[];
  next: {
    title: string;
    project: string;
    minutes: number;
    reason: string;
  } | null;
  sites: { host: string; samples: number }[];
};

export async function settings(): Promise<Connection | undefined> {
  return (await chrome.storage.local.get("connection")).connection as
    Connection | undefined;
}

export async function send(config: Connection, body: object) {
  const response = await fetch(`http://127.0.0.1:${config.port}/browser`, {
    method: "POST",
    credentials: "omit",
    redirect: "error",
    cache: "no-store",
    headers: {
      "Content-Type": "application/json",
      Authorization: "Bearer " + config.key,
    },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(4500),
  }).catch(() => {
    throw Error("Gotham is unavailable. Check the app or tunnel and port.");
  });
  if (!response.ok)
    throw Error(
      response.status === 403
        ? "Check the workspace key."
        : "Gotham rejected the request. Check the project and fields.",
    );
  return response.json();
}

export function pageLink(raw?: string) {
  if (!raw) return;
  const url = URL.parse(raw);
  if (!url || !["http:", "https:"].includes(url.protocol)) return;
  return url.origin + url.pathname;
}

export function sampleHost(raw: string | undefined, excluded: string[]) {
  const link = pageLink(raw);
  if (!link) return;
  const host = new URL(link).hostname.replace(/\.$/, "");
  if (
    !host.includes(".") ||
    !/^[a-z0-9.-]+$/.test(host) ||
    /^[0-9.]+$/.test(host)
  )
    return;
  if (
    ![...excluded, "local", "localhost"].some(
      (domain) => host === domain || host.endsWith("." + domain),
    )
  )
    return host;
}
