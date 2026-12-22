import { invoke, isTauri } from "@tauri-apps/api/core";
import { Effect } from "effect";

type Endpoint = "plan" | "library" | "github" | "calendar" | "health" | "intel";

async function request(endpoint: Endpoint, input?: unknown) {
  if (isTauri()) {
    return invoke(endpoint === "library" ? "local_library" : endpoint, {
      input,
    });
  }
  const response = await fetch("/api/" + endpoint, {
    headers: { "X-Gotham": "1", "Content-Type": "application/json" },
    method: input ? "POST" : "GET",
    body: input ? JSON.stringify(input) : undefined,
  });
  if (response.status === 409) throw "conflict";
  if (!response.ok)
    throw endpoint === "github"
      ? "GitHub unavailable. Check your gh login."
      : response.status === 400
        ? await response.text()
        : "Could not load data from Gotham.";
  return response.json();
}

export function api(endpoint: Endpoint, input?: unknown) {
  return Effect.runPromise(
    Effect.tryPromise({
      try: () => request(endpoint, input),
      catch: (reason) =>
        new Error(
          typeof reason === "string"
            ? reason
            : "Could not load data from Gotham.",
        ),
    }),
  );
}
