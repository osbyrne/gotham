import * as stylex from "@stylexjs/stylex";
import { Stream } from "effect";
import { Head, Subscription } from "effect/ui";
import { Html, HtmlHead, HtmlSubscription } from "effect/ui/html";
import {
  ConnectorMutationCmd,
  CopyTextCmd,
  FetchEvidenceCmd,
  IntelMutationCmd,
  LinkEntitiesCmd,
  LoadConnectorsCmd,
  LoadDossierCmd,
  LoadEntitiesCmd,
  LoadOverviewCmd,
  Message,
  Model,
  QuerySqlCmd,
  SaveFontCmd,
  SearchEventsCmd,
  StartOAuthCmd,
  SyncConnectorCmd,
  UpsertEntityCmd,
  asConnectors,
  asDossier,
  asEntities,
  asOverview,
  initialModel,
} from "./model";
import { styles } from "./styles";
import { darkTheme } from "./tokens.stylex";
import {
  fontFamilyFor,
  type ConnectorsState,
  type EntityDossier,
  type EntityRecord,
  type IntelOverview,
  type OAuthStartResponse,
  type PageId,
} from "./types";
import { icon } from "./ui";
import { renderConnectorsView } from "./views/connectors";
import { renderEventsView } from "./views/events";
import { renderInboxView } from "./views/inbox";
import { renderOntologyView } from "./views/ontology";
import { renderSettingsView } from "./views/settings";

const NAV_ITEMS: ReadonlyArray<{
  readonly id: PageId;
  readonly label: string;
  readonly glyph: string;
}> = [
  { id: "inbox", label: "Inbox", glyph: "sparkles" },
  { id: "ontology", label: "Ontology", glyph: "network" },
  { id: "events", label: "Events & SQL", glyph: "database" },
  { id: "connectors", label: "Connectors", glyph: "plug" },
];

export const GothamApp = Html.component({
  name: "GothamApp",
  model: Model,
  message: Message,
}).make({
  init: ($) =>
    $.set(initialModel()).run(
      LoadOverviewCmd.make({}),
      LoadConnectorsCmd.make({}),
      SearchEventsCmd.make({ query: "", source: "", kind: "", windowDays: "30" }),
    ),

  head: () => [Head.title("Gotham"), HtmlHead.lang("en")],

  subscriptions: ({ model }) => [
    HtmlSubscription.onMediaQuery("(prefers-color-scheme: dark)", (dark) =>
      Message.SystemDarkChanged({ dark }),
    ),
    HtmlSubscription.onVisibility((visible) => Message.VisibilityChanged({ visible })),
    HtmlSubscription.onWindow("focus", Message.AutoRefresh()),
    HtmlSubscription.onCustomEvent("gotham:synced", Message.AutoRefresh()),
    model.visible &&
      Subscription.make(
        "auto-refresh",
        Stream.tick("15 seconds").pipe(Stream.drop(1), Stream.as(Message.AutoRefresh())),
      ),
    HtmlSubscription.onDocument(
      "keydown",
      ({ key, meta, ctrl }) =>
        (meta || ctrl) && key.toLowerCase() === "k"
          ? Message.Navigate({ page: "events" })
          : undefined,
      { preventDefault: true },
    ),
  ],

  update: ($, message) => {
    const refreshCommands = () => [
      LoadOverviewCmd.make({}),
      LoadConnectorsCmd.make({}),
      ...($.model.page === "ontology"
        ? [
            LoadEntitiesCmd.make({
              kind: $.model.entityFilterKind,
              query: $.model.entityFilterQuery,
            }),
          ]
        : []),
      ...($.model.page === "events" && $.model.eventsTab === "search"
        ? [
            SearchEventsCmd.make({
              query: $.model.searchQuery,
              source: $.model.searchSource,
              kind: $.model.searchKind,
              windowDays: $.model.searchWindowDays,
            }),
          ]
        : []),
    ];

    return Message.match(message, {
      SystemDarkChanged: ({ dark }) => $.evolve({ theme: dark ? "dark" : "light" }),
      VisibilityChanged: ({ visible }) => {
        const becameVisible = visible && !$.model.visible;
        const next = $.evolve({ visible });
        return becameVisible && $.model.busyAction == null
          ? next.run(...refreshCommands())
          : next;
      },
      AutoRefresh: () =>
        $.model.busyAction == null ? $.run(...refreshCommands()) : $.model,

      SetFont: ({ font }) =>
        $.evolve({ font }).run(SaveFontCmd.make({ font })),

      Navigate: ({ page }) => {
        const next = $.evolve({ page, banner: null });
        if (page === "settings") {
          return next;
        }
        if (page === "ontology") {
          const entities = asEntities($.model);
          const cmds = [
            LoadEntitiesCmd.make({
              kind: $.model.entityFilterKind,
              query: $.model.entityFilterQuery,
            }),
          ];
          if ($.model.selectedEntityId == null && entities.length > 0) {
            return next
              .evolve({ selectedEntityId: entities[0].id })
              .run(...cmds, LoadDossierCmd.make({ idOrName: String(entities[0].id) }));
          }
          return next.run(...cmds);
        }
        if (page === "connectors") {
          return next.run(LoadConnectorsCmd.make({}));
        }
        if (page === "events") {
          return next.run(
            SearchEventsCmd.make({
              query: $.model.searchQuery,
              source: $.model.searchSource,
              kind: $.model.searchKind,
              windowDays: $.model.searchWindowDays,
            }),
          );
        }
        return next.run(LoadOverviewCmd.make({}));
      },

      DismissBanner: () => $.evolve({ banner: null }),

      OverviewLoaded: ({ data }) => {
        const overview = data as IntelOverview;
        const currentEntities = asEntities($.model);
        const entities = currentEntities.length > 0 ? currentEntities : overview.entities;
        return $.evolve({
          loading: false,
          busyAction: null,
          overview,
          entities,
        });
      },

      ConnectorsLoaded: ({ data }) =>
        $.evolve({
          connectors: data as ConnectorsState,
          busyAction: null,
        }),

      EntitiesLoaded: ({ entities }) => {
        const list = entities as ReadonlyArray<EntityRecord>;
        const next = $.evolve({ entities: list, busyAction: null });
        if ($.model.selectedEntityId == null && list.length > 0) {
          return next
            .evolve({ selectedEntityId: list[0].id })
            .run(LoadDossierCmd.make({ idOrName: String(list[0].id) }));
        }
        return next;
      },

      DossierLoaded: ({ dossier }) => {
        const d = dossier as EntityDossier;
        return $.evolve({
          dossier: d,
          selectedEntityId: d.entity.id,
          busyAction: null,
          showNewEntity: false,
          newEntityName: "",
          newEntityAliases: "",
          newEntitySummary: "",
          linkNotes: "",
        }).run(
          LoadEntitiesCmd.make({
            kind: $.model.entityFilterKind,
            query: $.model.entityFilterQuery,
          }),
        );
      },

      SearchLoaded: ({ events }) =>
        $.evolve({
          searchResults: events,
          busyAction: null,
        }),

      EvidenceLoaded: ({ decisionId, events }) =>
        $.evolve({
          evidenceForDecisionId: decisionId,
          evidenceEvents: events,
          busyAction: null,
        }),

      SqlLoaded: ({ result }) =>
        $.evolve({
          sqlResult: result,
          sqlError: null,
          busyAction: null,
        }),

      SqlFailed: ({ error }) =>
        $.evolve({
          sqlError: error,
          busyAction: null,
        }),

      ActionSucceeded: ({ text, refreshOverview, refreshConnectors }) => {
        let step = $.evolve({
          busyAction: null,
          banner: { kind: "success" as const, text },
          decisionFeedback: "",
          showNewCommitment: false,
          newCommitmentStatement: "",
          newCommitmentNotes: "",
          oauthClientSecretDraft: "",
          manualTokenDraft: "",
          manualLabelDraft: "",
        });
        if (refreshOverview) {
          step = step.run(LoadOverviewCmd.make({}));
        }
        if (refreshConnectors) {
          step = step.run(LoadConnectorsCmd.make({}));
        }
        return step;
      },

      OAuthStarted: ({ data }) => {
        const info = data as OAuthStartResponse;
        return $.evolve({
          busyAction: null,
          banner: {
            kind: "info" as const,
            text: `Opened ${info.provider} authorization in a new tab. Complete consent there; Gotham will update automatically.`,
          },
        }).run(LoadConnectorsCmd.make({}));
      },

      RequestFailed: ({ error }) =>
        $.evolve({
          loading: false,
          busyAction: null,
          banner: { kind: "error" as const, text: error },
        }),

      // Inbox actions
      UpdateDecisionFeedback: ({ value }) => $.evolve({ decisionFeedback: value }),

      ResolveDecision: ({ id, op }) =>
        $.evolve({ busyAction: "Updating decision…" }).run(
          IntelMutationCmd.make({
            payload: {
              op,
              id,
              feedback: $.model.decisionFeedback.trim() || null,
            },
            successText:
              op === "approve_decision"
                ? `Decision #${id} approved and executed.`
                : op === "reject_decision"
                  ? `Decision #${id} rejected.`
                  : `Decision #${id} undone.`,
            refreshOverview: true,
            refreshConnectors: false,
          }),
        ),

      InspectEvidence: ({ decisionId, ids }) =>
        $.evolve({ busyAction: "Loading evidence…" }).run(
          FetchEvidenceCmd.make({ decisionId, ids }),
        ),

      CloseEvidence: () =>
        $.evolve({ evidenceForDecisionId: null, evidenceEvents: [] }),

      UpdateCommitmentStatus: ({ id, status }) =>
        $.evolve({ busyAction: "Updating commitment…" }).run(
          IntelMutationCmd.make({
            payload: { op: "update_commitment", id, status },
            successText: `Commitment #${id} marked ${status}.`,
            refreshOverview: true,
            refreshConnectors: false,
          }),
        ),

      ToggleNewCommitment: () =>
        $.evolve({ showNewCommitment: !$.model.showNewCommitment }),
      UpdateNewCommitmentStatement: ({ value }) =>
        $.evolve({ newCommitmentStatement: value }),
      UpdateNewCommitmentDirection: ({ value }) =>
        $.evolve({ newCommitmentDirection: value }),
      UpdateNewCommitmentNotes: ({ value }) =>
        $.evolve({ newCommitmentNotes: value }),

      SubmitNewCommitment: () => {
        const statement = $.model.newCommitmentStatement.trim();
        if (!statement) return $.model;
        return $.evolve({ busyAction: "Recording commitment…" }).run(
          IntelMutationCmd.make({
            payload: {
              op: "record_commitment",
              statement,
              direction: $.model.newCommitmentDirection,
              notes: $.model.newCommitmentNotes.trim() || null,
            },
            successText: "Commitment recorded.",
            refreshOverview: true,
            refreshConnectors: false,
          }),
        );
      },

      SetBriefDays: ({ days }) => $.evolve({ briefDays: days }),

      GenerateBrief: () =>
        $.evolve({ busyAction: "Generating brief…" }).run(
          IntelMutationCmd.make({
            payload: { op: "brief", period_days: $.model.briefDays, persist: true },
            successText: `Generated ${$.model.briefDays}-day intelligence brief.`,
            refreshOverview: true,
            refreshConnectors: false,
          }),
        ),

      SyncLocal: () =>
        $.evolve({ busyAction: "Syncing local sources…" }).run(
          IntelMutationCmd.make({
            payload: { op: "sync", source: "all", bootstrap_ontology: true },
            successText: "Local sources synced and ontology bootstrapped.",
            refreshOverview: true,
            refreshConnectors: true,
          }),
        ),

      // Ontology actions
      SetEntityFilterKind: ({ kind }) =>
        $.evolve({ entityFilterKind: kind }).run(
          LoadEntitiesCmd.make({ kind, query: $.model.entityFilterQuery }),
        ),

      SetEntityFilterQuery: ({ query }) =>
        $.evolve({ entityFilterQuery: query }).run(
          LoadEntitiesCmd.make({ kind: $.model.entityFilterKind, query }),
        ),

      SelectEntity: ({ id }) =>
        $.evolve({ selectedEntityId: id, busyAction: "Loading dossier…" }).run(
          LoadDossierCmd.make({ idOrName: String(id) }),
        ),

      OpenEntityByName: ({ name }) =>
        $.evolve({ page: "ontology", busyAction: "Loading dossier…" }).run(
          LoadEntitiesCmd.make({ kind: "", query: "" }),
          LoadDossierCmd.make({ idOrName: name }),
        ),

      ToggleNewEntity: () => $.evolve({ showNewEntity: !$.model.showNewEntity }),
      UpdateNewEntityKind: ({ kind }) => $.evolve({ newEntityKind: kind }),
      UpdateNewEntityName: ({ value }) => $.evolve({ newEntityName: value }),
      UpdateNewEntityAliases: ({ value }) => $.evolve({ newEntityAliases: value }),
      UpdateNewEntitySummary: ({ value }) => $.evolve({ newEntitySummary: value }),

      SubmitNewEntity: () => {
        const name = $.model.newEntityName.trim();
        if (!name) return $.model;
        const aliases = $.model.newEntityAliases
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean);
        return $.evolve({ busyAction: "Saving entity…" }).run(
          UpsertEntityCmd.make({
            kind: $.model.newEntityKind,
            name,
            aliases,
            summary: $.model.newEntitySummary,
          }),
        );
      },

      UpdateLinkTarget: ({ value }) => $.evolve({ linkTargetId: value }),
      UpdateLinkRelation: ({ value }) => $.evolve({ linkRelation: value }),
      UpdateLinkNotes: ({ value }) => $.evolve({ linkNotes: value }),

      SubmitLinkEntities: () => {
        const dossier = asDossier($.model);
        const toId = Number($.model.linkTargetId);
        const relation = $.model.linkRelation.trim();
        if (!dossier || !Number.isFinite(toId) || toId <= 0 || !relation) {
          return $.evolve({
            banner: { kind: "error" as const, text: "Choose a target entity and relation." },
          });
        }
        return $.evolve({ busyAction: "Linking entities…" }).run(
          LinkEntitiesCmd.make({
            fromId: dossier.entity.id,
            toId,
            relation,
            notes: $.model.linkNotes,
          }),
        );
      },

      // Events & SQL actions
      SetEventsTab: ({ tab }) => {
        const next = $.evolve({ eventsTab: tab });
        if (tab === "sql" && $.model.sqlResult == null) {
          return next.run(QuerySqlCmd.make({ sql: $.model.sqlQuery }));
        }
        return next;
      },

      UpdateSearchQuery: ({ value }) => $.evolve({ searchQuery: value }),
      UpdateSearchSource: ({ value }) =>
        $.evolve({ searchSource: value }).run(
          SearchEventsCmd.make({
            query: $.model.searchQuery,
            source: value,
            kind: $.model.searchKind,
            windowDays: $.model.searchWindowDays,
          }),
        ),
      UpdateSearchKind: ({ value }) => $.evolve({ searchKind: value }),
      UpdateSearchWindow: ({ value }) =>
        $.evolve({ searchWindowDays: value }).run(
          SearchEventsCmd.make({
            query: $.model.searchQuery,
            source: $.model.searchSource,
            kind: $.model.searchKind,
            windowDays: value,
          }),
        ),
      RunSearch: () =>
        $.evolve({ busyAction: "Searching…" }).run(
          SearchEventsCmd.make({
            query: $.model.searchQuery,
            source: $.model.searchSource,
            kind: $.model.searchKind,
            windowDays: $.model.searchWindowDays,
          }),
        ),
      ToggleExpandEvent: ({ id }) =>
        $.evolve({
          expandedEventId: $.model.expandedEventId === id ? null : id,
        }),
      UpdateSqlQuery: ({ value }) => $.evolve({ sqlQuery: value }),
      UseSqlPreset: ({ sql }) =>
        $.evolve({ sqlQuery: sql, busyAction: "Running SQL…" }).run(
          QuerySqlCmd.make({ sql }),
        ),
      RunSql: () =>
        $.evolve({ busyAction: "Running SQL…" }).run(
          QuerySqlCmd.make({ sql: $.model.sqlQuery }),
        ),

      // Connectors actions
      ToggleConfigureProvider: ({ provider, currentClientId }) =>
        $.model.expandedProvider === provider
          ? $.evolve({
              expandedProvider: null,
              oauthClientIdDraft: "",
              oauthClientSecretDraft: "",
              manualTokenDraft: "",
              manualLabelDraft: "",
            })
          : $.evolve({
              expandedProvider: provider,
              oauthClientIdDraft: currentClientId,
              oauthClientSecretDraft: "",
              manualTokenDraft: "",
              manualLabelDraft: "",
            }),
      UpdateOAuthClientId: ({ value }) => $.evolve({ oauthClientIdDraft: value }),
      UpdateOAuthClientSecret: ({ value }) => $.evolve({ oauthClientSecretDraft: value }),
      SaveOAuthConfig: ({ provider }) =>
        $.evolve({ busyAction: `Saving ${provider} credentials…` }).run(
          ConnectorMutationCmd.make({
            payload: {
              op: "configure",
              provider,
              client_id: $.model.oauthClientIdDraft.trim(),
              client_secret: $.model.oauthClientSecretDraft.trim() || null,
            },
            successText: `Saved ${provider} OAuth credentials.`,
          }),
        ),
      UpdateManualToken: ({ value }) => $.evolve({ manualTokenDraft: value }),
      UpdateManualLabel: ({ value }) => $.evolve({ manualLabelDraft: value }),
      SaveManualToken: ({ provider }) => {
        const token = $.model.manualTokenDraft.trim();
        if (!token) return $.model;
        return $.evolve({ busyAction: `Connecting ${provider}…` }).run(
          ConnectorMutationCmd.make({
            payload: {
              op: "set_token",
              provider,
              access_token: token,
              account_label: $.model.manualLabelDraft.trim() || null,
            },
            successText: `Connected ${provider} with personal access token.`,
          }),
        );
      },
      StartOAuth: ({ provider }) =>
        $.evolve({ busyAction: `Starting ${provider} OAuth…` }).run(
          StartOAuthCmd.make({ provider }),
        ),
      DisconnectProvider: ({ provider }) =>
        $.evolve({ busyAction: `Disconnecting ${provider}…` }).run(
          ConnectorMutationCmd.make({
            payload: { op: "disconnect", provider },
            successText: `Disconnected ${provider}.`,
          }),
        ),
      SyncProvider: ({ provider }) =>
        $.evolve({ busyAction: `Syncing ${provider}…` }).run(
          SyncConnectorCmd.make({ provider }),
        ),
      CopyRedirectUri: ({ provider, uri }) =>
        $.run(CopyTextCmd.make({ provider, text: uri })),
      CopiedRedirectUri: ({ provider }) =>
        $.evolve({ copiedRedirectProvider: provider }),
    });
  },

  view: (h, model) => {
    const overview = asOverview(model);
    const connectors = asConnectors(model);
    const pendingCount = overview?.proposed.length ?? 0;
    const entityCount = overview?.entities.length ?? 0;
    const connectedProviders =
      connectors?.providers.filter((p) => p.connected).length ?? 0;

    return h.div
      .class(stylex.props(styles.shell, model.theme === "dark" && darkTheme).className)
      .style({ fontFamily: fontFamilyFor(model.font) })
      .children(
        // Left navigation rail
        h.aside.class(stylex.props(styles.sidebar).className).children(
          h.nav
            .class(stylex.props(styles.nav).className)
            .attr("aria-label", "Workspace")
            .children(
              ...NAV_ITEMS.map((item) => {
                const badge =
                  item.id === "inbox" && pendingCount > 0
                    ? String(pendingCount)
                    : item.id === "ontology" && entityCount > 0
                      ? String(entityCount)
                      : item.id === "connectors"
                        ? `${connectedProviders}/${connectors?.providers.length ?? 5}`
                        : null;
                return h.button
                  .attr("type", "button")
                  .attr("aria-current", model.page === item.id ? "page" : "false")
                  .class(stylex.props(styles.navBtn, model.page === item.id && styles.navBtnActive).className)
                  .on("click", Message.Navigate({ page: item.id }))
                  .children(
                    icon(h, item.glyph, 16),
                    item.label,
                    badge
                      ? h.span
                          .class(
                            stylex.props(
                              styles.navBadge,
                              item.id === "inbox" && pendingCount > 0 && styles.navBadgeAlert,
                            ).className,
                          )
                          .children(badge)
                      : null,
                  );
              }),
            ),
          h.button
            .attr("type", "button")
            .attr("aria-current", model.page === "settings" ? "page" : "false")
            .class(
              stylex.props(
                styles.navBtn,
                styles.navFootBtn,
                model.page === "settings" && styles.navBtnActive,
              ).className,
            )
            .on("click", Message.Navigate({ page: "settings" }))
            .children(icon(h, "settings", 16), "Settings"),
        ),

        // Main workspace column
        h.div.class(stylex.props(styles.mainCol).className).children(
          h.main.class(stylex.props(styles.content).className).children(
            model.busyAction
              ? h.div
                  .attrs({ role: "status", "aria-live": "polite" })
                  .class(stylex.props(styles.banner, styles.bannerInfo).className)
                  .children(h.span.children(model.busyAction))
              : null,
            model.banner
              ? h.div
                  .attrs({ role: "status", "aria-live": "polite" })
                  .class(
                    stylex.props(
                      styles.banner,
                      model.banner.kind === "error"
                        ? styles.bannerError
                        : model.banner.kind === "success"
                          ? styles.bannerSuccess
                          : styles.bannerInfo,
                    ).className,
                  )
                  .children(
                    h.span.children(model.banner.text),
                    h.button
                      .attr("type", "button")
                      .class(stylex.props(styles.btn, styles.btnGhost, styles.btnSmall).className)
                      .on("click", Message.DismissBanner())
                      .children(icon(h, "x", 13)),
                  )
              : null,

            model.page === "inbox"
              ? renderInboxView(h, model)
              : model.page === "ontology"
                ? renderOntologyView(h, model)
                : model.page === "events"
                  ? renderEventsView(h, model)
                  : model.page === "settings"
                    ? renderSettingsView(h, model)
                    : renderConnectorsView(h, model),
          ),
        ),
      );
  },
});
