import { Command, Component, UiSchema } from "effect/ui";
import { Effect, Schema } from "effect";
import { callApi } from "./api";
import {
  EntityKind,
  EventsTab,
  FONT_OPTIONS,
  FontId,
  PageId,
  ThemeMode,
  type ConnectorsState,
  type EntityDossier,
  type EntityRecord,
  type EventRecord,
  type IntelOverview,
  type OAuthStartResponse,
  type SqlResult,
} from "./types";

const AnyValue = Schema.Any;

export const Model = Schema.Struct({
  page: PageId,
  theme: ThemeMode,
  font: FontId,
  visible: Schema.Boolean,
  loading: Schema.Boolean,
  busyAction: Schema.NullOr(Schema.String),
  banner: Schema.NullOr(
    Schema.Struct({
      kind: Schema.Literals(["info", "success", "error"]),
      text: Schema.String,
    }),
  ),

  // Core loaded state
  overview: AnyValue, // IntelOverview | null
  connectors: AnyValue, // ConnectorsState | null

  // Inbox state
  decisionFeedback: Schema.String,
  evidenceEvents: AnyValue, // ReadonlyArray<EventRecord>
  evidenceForDecisionId: Schema.NullOr(Schema.Number),
  showNewCommitment: Schema.Boolean,
  newCommitmentStatement: Schema.String,
  newCommitmentDirection: Schema.Literals(["outbound", "inbound", "mutual"]),
  newCommitmentNotes: Schema.String,
  briefDays: Schema.Number,

  // Ontology & Dossier state
  entityFilterKind: Schema.String,
  entityFilterQuery: Schema.String,
  entities: AnyValue, // ReadonlyArray<EntityRecord>
  selectedEntityId: Schema.NullOr(Schema.Number),
  dossier: AnyValue, // EntityDossier | null
  showNewEntity: Schema.Boolean,
  newEntityKind: EntityKind,
  newEntityName: Schema.String,
  newEntityAliases: Schema.String,
  newEntitySummary: Schema.String,
  linkTargetId: Schema.String,
  linkRelation: Schema.String,
  linkNotes: Schema.String,

  // Events, Search & SQL Workbench state
  eventsTab: EventsTab,
  searchQuery: Schema.String,
  searchSource: Schema.String,
  searchKind: Schema.String,
  searchWindowDays: Schema.String,
  searchResults: AnyValue, // ReadonlyArray<EventRecord>
  expandedEventId: Schema.NullOr(Schema.Number),
  sqlQuery: Schema.String,
  sqlResult: AnyValue, // SqlResult | null
  sqlError: Schema.NullOr(Schema.String),

  // Connectors UI state
  expandedProvider: Schema.NullOr(Schema.String),
  oauthClientIdDraft: Schema.String,
  oauthClientSecretDraft: Schema.String,
  manualTokenDraft: Schema.String,
  manualLabelDraft: Schema.String,
  copiedRedirectProvider: Schema.NullOr(Schema.String),
});

export type Model = typeof Model.Type;

export const Message = UiSchema.TaggedEnum({
  // System & navigation
  SystemDarkChanged: { dark: Schema.Boolean },
  VisibilityChanged: { visible: Schema.Boolean },
  AutoRefresh: {},
  SetFont: { font: FontId },
  Navigate: { page: PageId },
  DismissBanner: {},

  // Data responses
  OverviewLoaded: { data: AnyValue },
  ConnectorsLoaded: { data: AnyValue },
  EntitiesLoaded: { entities: AnyValue },
  DossierLoaded: { dossier: AnyValue },
  SearchLoaded: { events: AnyValue },
  EvidenceLoaded: { decisionId: Schema.Number, events: AnyValue },
  SqlLoaded: { result: AnyValue },
  SqlFailed: { error: Schema.String },
  ActionSucceeded: { text: Schema.String, refreshOverview: Schema.Boolean, refreshConnectors: Schema.Boolean },
  OAuthStarted: { data: AnyValue },
  RequestFailed: { error: Schema.String },

  // Inbox actions
  UpdateDecisionFeedback: { value: Schema.String },
  ResolveDecision: { id: Schema.Number, op: Schema.Literals(["approve_decision", "reject_decision", "undo_decision"]) },
  InspectEvidence: { decisionId: Schema.Number, ids: Schema.Array(Schema.Number) },
  CloseEvidence: {},
  UpdateCommitmentStatus: { id: Schema.Number, status: Schema.Literals(["done", "cancelled", "open"]) },
  ToggleNewCommitment: {},
  UpdateNewCommitmentStatement: { value: Schema.String },
  UpdateNewCommitmentDirection: { value: Schema.Literals(["outbound", "inbound", "mutual"]) },
  UpdateNewCommitmentNotes: { value: Schema.String },
  SubmitNewCommitment: {},
  SetBriefDays: { days: Schema.Number },
  GenerateBrief: {},
  SyncLocal: {},

  // Ontology actions
  SetEntityFilterKind: { kind: Schema.String },
  SetEntityFilterQuery: { query: Schema.String },
  SelectEntity: { id: Schema.Number },
  OpenEntityByName: { name: Schema.String },
  ToggleNewEntity: {},
  UpdateNewEntityKind: { kind: EntityKind },
  UpdateNewEntityName: { value: Schema.String },
  UpdateNewEntityAliases: { value: Schema.String },
  UpdateNewEntitySummary: { value: Schema.String },
  SubmitNewEntity: {},
  UpdateLinkTarget: { value: Schema.String },
  UpdateLinkRelation: { value: Schema.String },
  UpdateLinkNotes: { value: Schema.String },
  SubmitLinkEntities: {},

  // Events & SQL actions
  SetEventsTab: { tab: EventsTab },
  UpdateSearchQuery: { value: Schema.String },
  UpdateSearchSource: { value: Schema.String },
  UpdateSearchKind: { value: Schema.String },
  UpdateSearchWindow: { value: Schema.String },
  RunSearch: {},
  ToggleExpandEvent: { id: Schema.Number },
  UpdateSqlQuery: { value: Schema.String },
  UseSqlPreset: { sql: Schema.String },
  RunSql: {},

  // Connectors actions
  ToggleConfigureProvider: { provider: Schema.String, currentClientId: Schema.String },
  UpdateOAuthClientId: { value: Schema.String },
  UpdateOAuthClientSecret: { value: Schema.String },
  SaveOAuthConfig: { provider: Schema.String },
  UpdateManualToken: { value: Schema.String },
  UpdateManualLabel: { value: Schema.String },
  SaveManualToken: { provider: Schema.String },
  StartOAuth: { provider: Schema.String },
  DisconnectProvider: { provider: Schema.String },
  SyncProvider: { provider: Schema.String },
  CopyRedirectUri: { provider: Schema.String, uri: Schema.String },
  CopiedRedirectUri: { provider: Schema.String },
});

export type Message = typeof Message.Type;

export const DEFAULT_SQL =
  "SELECT source, kind, count(*) AS events, datetime(max(occurred_at),'unixepoch','localtime') AS latest\nFROM event\nGROUP BY source, kind\nORDER BY events DESC";

const FONT_STORAGE_KEY = "gotham.font";

function loadSavedFont(): FontId {
  try {
    if (typeof window === "undefined") return "system";
    const stored = window.localStorage.getItem(FONT_STORAGE_KEY);
    if (stored && FONT_OPTIONS.some((opt) => opt.id === stored)) {
      return stored as FontId;
    }
  } catch {
    // Ignore storage access errors
  }
  return "system";
}

export function initialModel(): Model {
  return {
    page: "inbox",
    theme: "light",
    font: loadSavedFont(),
    visible: true,
    loading: true,
    busyAction: null,
    banner: null,
    overview: null,
    connectors: null,
    decisionFeedback: "",
    evidenceEvents: [],
    evidenceForDecisionId: null,
    showNewCommitment: false,
    newCommitmentStatement: "",
    newCommitmentDirection: "outbound",
    newCommitmentNotes: "",
    briefDays: 7,
    entityFilterKind: "",
    entityFilterQuery: "",
    entities: [],
    selectedEntityId: null,
    dossier: null,
    showNewEntity: false,
    newEntityKind: "person",
    newEntityName: "",
    newEntityAliases: "",
    newEntitySummary: "",
    linkTargetId: "",
    linkRelation: "works_with",
    linkNotes: "",
    eventsTab: "search",
    searchQuery: "",
    searchSource: "",
    searchKind: "",
    searchWindowDays: "30",
    searchResults: [],
    expandedEventId: null,
    sqlQuery: DEFAULT_SQL,
    sqlResult: null,
    sqlError: null,
    expandedProvider: null,
    oauthClientIdDraft: "",
    oauthClientSecretDraft: "",
    manualTokenDraft: "",
    manualLabelDraft: "",
    copiedRedirectProvider: null,
  };
}

// Strongly typed accessors for AnyValue model slices
export const asOverview = (m: Model): IntelOverview | null => m.overview as IntelOverview | null;
export const asConnectors = (m: Model): ConnectorsState | null => m.connectors as ConnectorsState | null;
export const asEntities = (m: Model): ReadonlyArray<EntityRecord> =>
  (m.entities as ReadonlyArray<EntityRecord>) ?? [];
export const asDossier = (m: Model): EntityDossier | null => m.dossier as EntityDossier | null;
export const asEvents = (m: Model): ReadonlyArray<EventRecord> =>
  (m.searchResults as ReadonlyArray<EventRecord>) ?? [];
export const asEvidence = (m: Model): ReadonlyArray<EventRecord> =>
  (m.evidenceEvents as ReadonlyArray<EventRecord>) ?? [];
export const asSqlResult = (m: Model): SqlResult | null => m.sqlResult as SqlResult | null;

// --- Effect UI Commands ---

export const LoadOverviewCmd = Command.make("LoadOverview", {}, () =>
  callApi<IntelOverview>("intel", { op: "overview" }).pipe(
    Effect.match({
      onSuccess: (data) => Message.OverviewLoaded({ data }),
      onFailure: (e) => Message.RequestFailed({ error: e.message }),
    }),
  ),
);

export const LoadConnectorsCmd = Command.make("LoadConnectors", {}, () =>
  callApi<ConnectorsState>("connectors", { op: "list" }).pipe(
    Effect.match({
      onSuccess: (data) => Message.ConnectorsLoaded({ data }),
      onFailure: (e) => Message.RequestFailed({ error: e.message }),
    }),
  ),
);

export const LoadEntitiesCmd = Command.make(
  "LoadEntities",
  { args: { kind: Schema.String, query: Schema.String } },
  ({ kind, query }) =>
    callApi<{ entities: ReadonlyArray<EntityRecord> }>("intel", {
      op: "list_entities",
      kind: kind || null,
      query: query.trim() || null,
      limit: 200,
    }).pipe(
      Effect.match({
        onSuccess: ({ entities }) => Message.EntitiesLoaded({ entities }),
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    ),
);

export const LoadDossierCmd = Command.make(
  "LoadDossier",
  { args: { idOrName: Schema.String } },
  ({ idOrName }) =>
    callApi<EntityDossier>("intel", {
      op: "get_entity",
      id_or_name: idOrName,
    }).pipe(
      Effect.match({
        onSuccess: (dossier) => Message.DossierLoaded({ dossier }),
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    ),
);

export const SearchEventsCmd = Command.make(
  "SearchEvents",
  {
    args: {
      query: Schema.String,
      source: Schema.String,
      kind: Schema.String,
      windowDays: Schema.String,
    },
  },
  ({ query, source, kind, windowDays }) => {
    const days = Number(windowDays);
    const startTs =
      Number.isFinite(days) && days > 0 ? Math.floor(Date.now() / 1000) - days * 86400 : null;
    return callApi<{ events: ReadonlyArray<EventRecord> }>("intel", {
      op: "search",
      query: query.trim() || null,
      source: source || null,
      kind: kind.trim() || null,
      start_ts: startTs,
      limit: 100,
    }).pipe(
      Effect.match({
        onSuccess: ({ events }) => Message.SearchLoaded({ events }),
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    );
  },
);

export const FetchEvidenceCmd = Command.make(
  "FetchEvidence",
  { args: { decisionId: Schema.Number, ids: Schema.Array(Schema.Number) } },
  ({ decisionId, ids }) =>
    callApi<{ events: ReadonlyArray<EventRecord> }>("intel", {
      op: "get_events",
      ids,
    }).pipe(
      Effect.match({
        onSuccess: ({ events }) => Message.EvidenceLoaded({ decisionId, events }),
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    ),
);

export const QuerySqlCmd = Command.make("QuerySql", { args: { sql: Schema.String } }, ({ sql }) =>
  callApi<SqlResult>("intel", { op: "query_sql", sql, limit: 200 }).pipe(
    Effect.match({
      onSuccess: (result) => Message.SqlLoaded({ result }),
      onFailure: (e) => Message.SqlFailed({ error: e.message }),
    }),
  ),
);

export const IntelMutationCmd = Command.make(
  "IntelMutation",
  {
    args: {
      payload: AnyValue,
      successText: Schema.String,
      refreshOverview: Schema.Boolean,
      refreshConnectors: Schema.Boolean,
    },
  },
  ({ payload, successText, refreshOverview, refreshConnectors }) =>
    callApi<unknown>("intel", payload as Record<string, unknown>).pipe(
      Effect.match({
        onSuccess: () =>
          Message.ActionSucceeded({
            text: successText,
            refreshOverview,
            refreshConnectors,
          }),
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    ),
);

export const UpsertEntityCmd = Command.make(
  "UpsertEntity",
  {
    args: {
      kind: EntityKind,
      name: Schema.String,
      aliases: Schema.Array(Schema.String),
      summary: Schema.String,
    },
  },
  ({ kind, name, aliases, summary }) =>
    callApi<EntityDossier>("intel", {
      op: "upsert_entity",
      kind,
      name,
      aliases,
      summary: summary.trim() || null,
    }).pipe(
      Effect.match({
        onSuccess: (dossier) => Message.DossierLoaded({ dossier }),
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    ),
);

export const LinkEntitiesCmd = Command.make(
  "LinkEntities",
  {
    args: {
      fromId: Schema.Number,
      toId: Schema.Number,
      relation: Schema.String,
      notes: Schema.String,
    },
  },
  ({ fromId, toId, relation, notes }) =>
    callApi<{ dossier: EntityDossier }>("intel", {
      op: "link_entities",
      from_entity_id: fromId,
      to_entity_id: toId,
      relation,
      notes: notes.trim() || null,
    }).pipe(
      Effect.match({
        onSuccess: ({ dossier }) => Message.DossierLoaded({ dossier }),
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    ),
);

export const ConnectorMutationCmd = Command.make(
  "ConnectorMutation",
  { args: { payload: AnyValue, successText: Schema.String } },
  ({ payload, successText }) =>
    callApi<ConnectorsState>("connectors", payload as Record<string, unknown>).pipe(
      Effect.match({
        onSuccess: (data) =>
          Message.ActionSucceeded({
            text: successText,
            refreshOverview: false,
            refreshConnectors: true,
          }),
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    ),
);

export const StartOAuthCmd = Command.make(
  "StartOAuth",
  { args: { provider: Schema.String } },
  ({ provider }) =>
    callApi<OAuthStartResponse>("connectors", { op: "start_auth", provider }).pipe(
      Effect.tap((data) =>
        Effect.sync(() => {
          if (typeof window !== "undefined" && data.authorize_url && !data.browser_opened) {
            window.open(data.authorize_url, "_blank", "noopener,noreferrer");
          }
        }),
      ),
      Effect.match({
        onSuccess: (data) => Message.OAuthStarted({ data }),
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    ),
);

export const SyncConnectorCmd = Command.make(
  "SyncConnector",
  { args: { provider: Schema.String } },
  ({ provider }) =>
    callApi<{
      results: ReadonlyArray<{
        provider: string;
        ingested: number;
        entities_upserted: number;
        error: string | null;
      }>;
    }>("connectors", { op: "sync", provider }).pipe(
      Effect.match({
        onSuccess: ({ results }) => {
          const errors = results.filter((r) => r.error).map((r) => `${r.provider}: ${r.error}`);
          if (errors.length > 0) {
            return Message.RequestFailed({ error: errors.join(" ; ") });
          }
          const ingested = results.reduce((sum, r) => sum + r.ingested, 0);
          const entities = results.reduce((sum, r) => sum + r.entities_upserted, 0);
          return Message.ActionSucceeded({
            text: `Synced ${provider}: ${ingested} events, ${entities} entities updated.`,
            refreshOverview: true,
            refreshConnectors: true,
          });
        },
        onFailure: (e) => Message.RequestFailed({ error: e.message }),
      }),
    ),
);

export const CopyTextCmd = Command.make(
  "CopyText",
  { args: { provider: Schema.String, text: Schema.String } },
  ({ provider, text }) =>
    Effect.tryPromise(() => navigator.clipboard.writeText(text)).pipe(
      Effect.match({
        onSuccess: () => Message.CopiedRedirectUri({ provider }),
        onFailure: () => Component.noop,
      }),
    ),
);

export const SaveFontCmd = Command.make(
  "SaveFont",
  { args: { font: FontId } },
  ({ font }) =>
    Effect.sync(() => {
      try {
        if (typeof window !== "undefined") {
          window.localStorage.setItem(FONT_STORAGE_KEY, font);
        }
      } catch {
        // Ignore storage access errors
      }
      return Component.noop;
    }),
);
