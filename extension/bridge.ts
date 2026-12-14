export const LOCAL_PORTS = [4782, 4781] as const;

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
export type PairStart = {
  session_id: string;
  poll_secret: string;
  code: string;
  pair_url: string;
};
export type PairPoll =
  | { status: "pending" }
  | { status: "approved"; token: string };

export class OfflineError extends Error {
  constructor(message = "Disconnected. Please run the Gotham app.") {
    super(message);
    this.name = "OfflineError";
  }
}

export class AuthError extends Error {
  constructor(message = "Passkey verification required.") {
    super(message);
    this.name = "AuthError";
  }
}

export async function settings(): Promise<Connection | undefined> {
  return (await chrome.storage.local.get("connection")).connection as
    | Connection
    | undefined;
}

export async function probe(port: number): Promise<boolean> {
  try {
    const response = await fetch(`http://127.0.0.1:${port}/browser/status`, {
      method: "GET",
      credentials: "omit",
      redirect: "error",
      cache: "no-store",
      signal: AbortSignal.timeout(1200),
    });
    return response.ok;
  } catch {
    return false;
  }
}

export async function discoverPort(): Promise<number | undefined> {
  const results = await Promise.all(
    LOCAL_PORTS.map(async (port) => ((await probe(port)) ? port : undefined)),
  );
  return results.find(
    (port): port is (typeof LOCAL_PORTS)[number] => port !== undefined,
  );
}

export async function startPairing(port: number): Promise<PairStart> {
  const response = await fetch(`http://127.0.0.1:${port}/browser/pair/start`, {
    method: "POST",
    credentials: "omit",
    redirect: "error",
    cache: "no-store",
    signal: AbortSignal.timeout(4500),
  }).catch(() => {
    throw new OfflineError();
  });
  if (!response.ok) {
    throw new Error("Could not start Gotham pairing.");
  }
  return response.json();
}

export async function pollPairing(
  port: number,
  session_id: string,
  poll_secret: string,
): Promise<PairPoll> {
  const response = await fetch(
    `http://127.0.0.1:${port}/browser/pair/complete`,
    {
      method: "POST",
      credentials: "omit",
      redirect: "error",
      cache: "no-store",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ session_id, poll_secret }),
      signal: AbortSignal.timeout(4500),
    },
  ).catch(() => {
    throw new OfflineError();
  });
  if (!response.ok) {
    throw new Error("Pairing session expired or was rejected.");
  }
  return response.json();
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
    throw new OfflineError();
  });
  if (!response.ok) {
    if (response.status === 403) throw new AuthError();
    throw new Error(
      "Gotham rejected the request. Check the project and fields.",
    );
  }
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
