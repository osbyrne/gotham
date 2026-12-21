import { describe, expect, mock, test } from "bun:test";
import { Effect } from "effect";
import { HtmlServer } from "effect/ui/html";
import { APP_SCREENS, rankQueue } from "./data";

// Bun executes raw .ts without the Vite/Babel StyleX compiler plugin.
// Stub StyleX compile-time APIs so we can SSR-test Effect UI components directly.
mock.module("@stylexjs/stylex", () => ({
  defineVars: (vars: Record<string, string>) => vars,
  createTheme: () => ({ $$css: true, theme: "dark" }),
  create: (styles: Record<string, unknown>) =>
    Object.fromEntries(Object.keys(styles).map((key) => [key, { $$css: true, [key]: key }])),
  props: (...args: ReadonlyArray<unknown>) => ({
    className: args
      .filter((a): a is Record<string, unknown> => !!a && typeof a === "object")
      .flatMap((a) => Object.keys(a).filter((k) => k !== "$$css"))
      .join(" "),
  }),
}));

describe("Gotham landing queue simulator", () => {
  test("keeps active focus first even when it exceeds available time", () => {
    const ranked = rankQueue({
      capacity: 15,
      activeId: "t-essor",
      deferredIds: [],
      helionStalled: true,
    });
    expect(ranked[0]?.task.id).toBe("t-essor");
    expect(ranked[0]?.active).toBe(true);
    expect(ranked[0]?.fitsCapacity).toBe(false);
  });

  test("prioritizes due and priority tasks, then tasks fitting available time and stalled projects", () => {
    const ranked = rankQueue({
      capacity: 15,
      activeId: null,
      deferredIds: ["t-essor", "t-helion-decision"],
      helionStalled: true,
    });
    expect(ranked[0]?.task.id).toBe("t-helion-sample");
    expect(ranked[0]?.task.stalledProject).toBe(true);
    expect(ranked[1]?.task.id).toBe("t-wikigems");
  });

  test("updates rationale when stalled project toggle changes", () => {
    const stalled = rankQueue({
      capacity: 15,
      activeId: null,
      deferredIds: ["t-essor", "t-helion-decision"],
      helionStalled: true,
    });
    const moving = rankQueue({
      capacity: 15,
      activeId: null,
      deferredIds: ["t-essor", "t-helion-decision"],
      helionStalled: false,
    });
    expect(stalled[0]?.reason).toContain("stalled");
    expect(moving[0]?.reason).not.toContain("stalled");
  });
});

describe("Gotham landing Effect UI SSR", () => {
  test("renders LandingPage cleanly with all app screenshots and zero failures", async () => {
    const { LandingPage } = await import("./App");
    const rendered = await Effect.runPromise(HtmlServer.renderToHtml(LandingPage, {}));
    expect(rendered.failures).toEqual([]);
    expect(rendered.head).toContain("Gotham");
    expect(rendered.html).toContain("What deserves your attention next?");
    for (const screen of APP_SCREENS) {
      expect(rendered.html).toContain(screen.lightSrc);
    }
    expect(rendered.html).toContain("bun install --frozen-lockfile");
  });
});
