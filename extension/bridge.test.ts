import { expect, test } from "bun:test";
import {
  AuthError,
  OfflineError,
  discoverPort,
  pageLink,
  sampleHost,
  send,
} from "./bridge";

test("task drafts omit credentials, queries and fragments", () => {
  expect(pageLink("https://name:secret@example.org/p/7?q=private#token")).toBe(
    "https://example.org/p/7",
  );
  for (const raw of [
    undefined,
    "chrome://settings",
    "file:///private",
    "data:text/plain,hello",
    "bad",
  ])
    expect(pageLink(raw)).toBeUndefined();
});

test("site samples contain only the hostname and respect domain boundaries", () => {
  const exclusions = ["example.org"];
  expect(
    sampleHost("https://notexample.org:9000/private?q=x", exclusions),
  ).toBe("notexample.org");
  for (const host of [
    "EXAMPLE.org",
    "www.example.org.",
    "localhost",
    "router.local",
    "127.0.0.1",
    "[::1]",
    "printer",
  ])
    expect(sampleHost("https://" + host, exclusions)).toBeUndefined();
});

test("discoverPort prefers Mac app 4782 over web server 4781 and returns undefined when offline", async () => {
  const originalFetch = globalThis.fetch;
  try {
    let up = new Set<number>([4782, 4781]);
    globalThis.fetch = (async (input: string | URL | Request) => {
      const url = new URL(typeof input === "string" ? input : input.toString());
      const port = Number(url.port);
      if (up.has(port) && url.pathname === "/browser/status") {
        return new Response(JSON.stringify({ ok: true, port }), { status: 200 });
      }
      throw new TypeError("Connection refused");
    }) as unknown as typeof fetch;

    expect(await discoverPort()).toBe(4782);

    up = new Set([4781]);
    expect(await discoverPort()).toBe(4781);

    up = new Set();
    expect(await discoverPort()).toBeUndefined();
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test("send throws OfflineError on network failure and AuthError on 403", async () => {
  const originalFetch = globalThis.fetch;
  const conn = { port: 4782, key: "secret", tracking: false, excluded: [] };
  try {
    globalThis.fetch = (async () => {
      throw new TypeError("Failed to fetch");
    }) as unknown as typeof fetch;
    await expect(send(conn, { op: "summary" })).rejects.toBeInstanceOf(
      OfflineError,
    );

    globalThis.fetch = (async () =>
      new Response(null, { status: 403 })) as unknown as typeof fetch;
    await expect(send(conn, { op: "summary" })).rejects.toBeInstanceOf(
      AuthError,
    );
  } finally {
    globalThis.fetch = originalFetch;
  }
});
