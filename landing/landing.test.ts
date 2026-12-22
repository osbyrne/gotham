import { describe, expect, mock, test } from "bun:test";
import { Effect } from "effect";
import { HtmlServer } from "effect/ui/html";
import { STORY } from "./data";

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

describe("Gotham story landing page", () => {
  test("defines multiple story chapters with Lorem Ipsum copy", () => {
    expect(STORY.chapters.length).toBeGreaterThanOrEqual(3);
    for (const chapter of STORY.chapters) {
      expect(chapter.heading.length).toBeGreaterThan(0);
      expect(chapter.paragraphs.length).toBeGreaterThan(0);
    }
  });

  test("renders LandingPage cleanly as a story ending with a fake download button", async () => {
    const { LandingPage } = await import("./App");
    const rendered = await Effect.runPromise(HtmlServer.renderToHtml(LandingPage, {}));
    expect(rendered.failures).toEqual([]);
    expect(rendered.head).toContain("Gotham");
    expect(rendered.html).toContain(STORY.title);
    expect(rendered.html).toContain(STORY.lead);
    for (const chapter of STORY.chapters) {
      expect(rendered.html).toContain(chapter.heading);
      for (const paragraph of chapter.paragraphs) {
        expect(rendered.html).toContain(paragraph);
      }
    }
    expect(rendered.html).toContain(`<button`);
    expect(rendered.html).toContain(STORY.ending.downloadLabel);
    expect(rendered.html).not.toContain("What deserves your attention next?");
    expect(rendered.html).not.toContain("bun install --frozen-lockfile");
  });
});
