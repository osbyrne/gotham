import { describe, expect, mock, test } from "bun:test";
import { Effect } from "effect";
import { HtmlServer } from "effect/ui/html";
import {
  APP_TITLE,
  FALLBACK_DOWNLOAD_URL,
  NIX_APP_STORE_SITE_URL,
  NIX_APP_STORE_URL,
  resolveLatestRelease,
} from "./data";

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

describe("Gotham landing page", () => {
  test("resolves the latest GitHub .dmg asset URL", () => {
    const info = resolveLatestRelease({
      tag_name: "v0.1.0",
      assets: [
        {
          name: "Gotham-Blood-0.1.0-macos-arm64.dmg.sig",
          browser_download_url: "https://example.com/Gotham.dmg.sig",
        },
        {
          name: "Gotham-Blood-0.1.0-macos-arm64.dmg",
          browser_download_url: "https://example.com/Gotham.dmg",
        },
      ],
    });
    expect(info).toEqual({
      tagName: "v0.1.0",
      downloadUrl: "https://example.com/Gotham.dmg",
    });
  });

  test("falls back to GitHub latest release URL when no .dmg asset is present", () => {
    expect(resolveLatestRelease({ tag_name: "v0.1.0", assets: [] })).toEqual({
      tagName: "v0.1.0",
      downloadUrl: FALLBACK_DOWNLOAD_URL,
    });
  });

  test("renders app title, Apple .dmg download link, and Nix App Store button", async () => {
    const { LandingPage } = await import("./App");
    const rendered = await Effect.runPromise(HtmlServer.renderToHtml(LandingPage, {}));
    expect(rendered.failures).toEqual([]);
    expect(rendered.head).toContain(APP_TITLE);
    expect(rendered.html).toContain(`<h1`);
    expect(rendered.html).toContain(APP_TITLE);
    expect(rendered.html).toContain(`src="/gotham/gotham.png"`);
    expect(rendered.html).toContain(`<canvas`);
    expect(rendered.html.indexOf(`>${APP_TITLE}</h1>`)).toBeLessThan(
      rendered.html.indexOf(`src="/gotham/gotham.png"`),
    );
    expect(rendered.html).toContain(`href="${FALLBACK_DOWNLOAD_URL}"`);
    expect(rendered.html).toContain("Download Latest (.dmg)");
    expect(rendered.html).toContain(`href="${NIX_APP_STORE_URL.replaceAll("&", "&amp;")}"`);
    expect(rendered.html).toContain("Download with Nix App Store");
    expect(rendered.html).toContain("/gotham/nix-app-store-icon.png");
    expect(rendered.html).toContain(`href="${NIX_APP_STORE_SITE_URL}"`);
    expect(rendered.html).toContain("Curious about the Nix App Store?");
    expect(rendered.html).not.toContain("Lorem ipsum");
  });
});
