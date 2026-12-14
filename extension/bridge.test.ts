import { expect, test } from "bun:test";
import { pageLink, sampleHost } from "./bridge";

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
