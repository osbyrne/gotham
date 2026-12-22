import { describe, expect, mock, test } from "bun:test";
import { Effect } from "effect";
import { Html, HtmlServer } from "effect/ui/html";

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

describe("Gotham Palantir Effect UI", () => {
  test("renders GothamApp shell with navigation for Inbox, Ontology, Events & SQL, and Connectors", async () => {
    const { GothamApp } = await import("./App");
    const rendered = await Effect.runPromise(HtmlServer.renderToHtml(GothamApp, {}));
    expect(rendered.failures).toEqual([]);
    expect(rendered.head).toContain("Gotham");
    expect(rendered.html).toContain("Inbox");
    expect(rendered.html).toContain("Ontology");
    expect(rendered.html).toContain("Events &amp; SQL");
    expect(rendered.html).toContain("Connectors");
    expect(rendered.html).toContain("Settings");
    expect(rendered.html).not.toContain("gotham.svg");
    expect(rendered.html).not.toContain("INTEL");
    expect(rendered.html).not.toContain("Toggle color theme");
    expect(rendered.html).not.toContain("Quick Search");
    expect(rendered.html).not.toContain("Sync local");
    expect(rendered.html).not.toContain(">Refresh<");
    expect(rendered.html).not.toContain("<header");
  });

  test("renders Ontology dossier with interactive SVG relationship graph", async () => {
    const { initialModel, Message, Model } = await import("./model");
    const { renderOntologyView } = await import("./views/ontology");
    const m = {
      ...initialModel(),
      page: "ontology" as const,
      selectedEntityId: 1,
      entities: [
        {
          id: 1,
          kind: "person" as const,
          name: "Ada Lovelace",
          canonical_key: "person:ada lovelace",
          aliases: ["ada@acme.io"],
          metadata: {},
          summary: "Principal architect",
          created_at: 1000,
          updated_at: 1000,
          event_count: 3,
          open_commitments: 1,
        },
      ],
      dossier: {
        entity: {
          id: 1,
          kind: "person" as const,
          name: "Ada Lovelace",
          canonical_key: "person:ada lovelace",
          aliases: ["ada@acme.io"],
          metadata: {},
          summary: "Principal architect",
          created_at: 1000,
          updated_at: 1000,
          event_count: 3,
          open_commitments: 1,
        },
        outgoing_edges: [
          {
            id: 10,
            from_entity_id: 1,
            to_entity_id: 2,
            to_name: "Acme Corp",
            relation: "works_at",
            confidence: 0.95,
            evidence_event_id: null,
            notes: "Synced from Google Contacts",
            created_at: 1000,
          },
        ],
        incoming_edges: [],
        recent_events: [],
        commitments: [],
      },
    };
    const Harness = Html.component({
      name: "OntologyHarness",
      model: Model,
      message: Message,
    }).make({
      init: () => m,
      update: ($) => $.model,
      view: (h, model) => renderOntologyView(h, model),
    });
    const rendered = await Effect.runPromise(HtmlServer.renderToHtml(Harness, {}));
    expect(rendered.failures).toEqual([]);
    expect(rendered.html).toContain("Ada Lovelace");
    expect(rendered.html).toContain("Acme Corp");
    expect(rendered.html).toContain("works_at");
    expect(rendered.html).toContain("<svg");
  });

  test("renders OAuth Connectors cards with redirect URI and capabilities", async () => {
    const { initialModel, Message, Model } = await import("./model");
    const { renderConnectorsView } = await import("./views/connectors");
    const m = {
      ...initialModel(),
      page: "connectors" as const,
      expandedProvider: "google",
      connectors: {
        oauth_port: 4785,
        providers: [
          {
            provider: "google",
            name: "Google",
            subtitle: "Gmail, Google Calendar, Contacts & Tasks",
            capabilities: ["gmail", "calendar", "contacts", "tasks"],
            scopes: "openid email",
            redirect_uri: "http://127.0.0.1:4785/oauth/callback/google",
            docs_url: "https://console.cloud.google.com/apis/credentials",
            env_client_id: "GOTHAM_GOOGLE_CLIENT_ID",
            env_client_secret: "GOTHAM_GOOGLE_CLIENT_SECRET",
            requires_client_secret: false,
            supports_manual_token: false,
            client_id: "",
            has_client_id: false,
            has_client_secret: false,
            credentials_from_env: false,
            configured: false,
            connected: false,
            status: "disconnected" as const,
            account_id: "",
            account_label: "",
            expires_at: null,
            last_error: null,
            updated_at: null,
            event_count: 0,
            sync_state: null,
          },
        ],
        local_sync_state: [],
      },
    };
    const Harness = Html.component({
      name: "ConnectorsHarness",
      model: Model,
      message: Message,
    }).make({
      init: () => m,
      update: ($) => $.model,
      view: (h, model) => renderConnectorsView(h, model),
    });
    const rendered = await Effect.runPromise(HtmlServer.renderToHtml(Harness, {}));
    expect(rendered.failures).toEqual([]);
    expect(rendered.html).toContain("Google");
    expect(rendered.html).toContain("http://127.0.0.1:4785/oauth/callback/google");
    expect(rendered.html).not.toContain("Connect Google");
    expect(rendered.html).toContain("Desktop app OAuth client");

    m.connectors.providers[0]!.configured = true;
    const ready = await Effect.runPromise(HtmlServer.renderToHtml(Harness, {}));
    expect(ready.html).toContain("Connect Google");
  });

  test("renders Settings view with OS Default font selector", async () => {
    const { initialModel, Message, Model } = await import("./model");
    const { renderSettingsView } = await import("./views/settings");
    const m = { ...initialModel(), page: "settings" as const };
    expect(m.font).toBe("system");
    const Harness = Html.component({
      name: "SettingsHarness",
      model: Model,
      message: Message,
    }).make({
      init: () => m,
      update: ($) => $.model,
      view: (h, model) => renderSettingsView(h, model),
    });
    const rendered = await Effect.runPromise(HtmlServer.renderToHtml(Harness, {}));
    expect(rendered.failures).toEqual([]);
    expect(rendered.html).toContain("OS Default");
    expect(rendered.html).toContain("System Monospace");
    expect(rendered.html).toContain("Application font");
  });

  test("formats rates, timestamps, and snippets cleanly", async () => {
    const { formatRate, formatTime, snippet } = await import("./types");
    expect(formatRate(null)).toBe("n/a");
    expect(formatRate(0.754)).toBe("75%");
    expect(formatTime(null)).toBe("Never");
    expect(snippet("hello   world", 8)).toBe("hello w…");
  });
});
