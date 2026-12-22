import { invoke, isTauri } from "@tauri-apps/api/core";
import { Effect } from "effect";

export type Endpoint = "intel" | "connectors";

async function request<T>(endpoint: Endpoint, input: Record<string, unknown>): Promise<T> {
  if (isTauri()) {
    return invoke<T>(endpoint, { input });
  }
  const response = await fetch(`/api/${endpoint}`, {
    headers: { "X-Gotham": "1", "Content-Type": "application/json" },
    method: "POST",
    body: JSON.stringify(input),
  });
  if (!response.ok) {
    const text = await response.text().catch(() => "");
    throw new Error(text.trim() || `Request failed (${response.status})`);
  }
  return response.json() as Promise<T>;
}

export function callApi<T>(
  endpoint: Endpoint,
  input: Record<string, unknown>,
): Effect.Effect<T, Error> {
  return Effect.tryPromise({
    try: () => request<T>(endpoint, input),
    catch: (reason) =>
      reason instanceof Error
        ? reason
        : new Error(typeof reason === "string" ? reason : "Request to Gotham failed."),
  });
}
