import { Schema } from "effect";

export const PageId = Schema.Literals(["inbox", "ontology", "events", "connectors", "settings"]);
export type PageId = typeof PageId.Type;

export const FontId = Schema.Literals(["system", "mono", "serif", "helvetica", "avenir", "menlo"]);
export type FontId = typeof FontId.Type;

export interface FontOption {
  readonly id: FontId;
  readonly label: string;
  readonly family: string;
  readonly description: string;
}

export const FONT_OPTIONS: ReadonlyArray<FontOption> = [
  {
    id: "system",
    label: "OS Default",
    family: "-apple-system, BlinkMacSystemFont, system-ui, sans-serif",
    description: "Native operating system UI typeface",
  },
  {
    id: "mono",
    label: "System Monospace",
    family: '"SF Mono", ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace',
    description: "Fixed-width terminal typeface",
  },
  {
    id: "serif",
    label: "System Serif",
    family: '"New York", ui-serif, Georgia, "Times New Roman", serif',
    description: "Editorial dossier serif",
  },
  {
    id: "helvetica",
    label: "Helvetica Neue",
    family: '"Helvetica Neue", Helvetica, Arial, sans-serif',
    description: "Swiss neo-grotesque",
  },
  {
    id: "avenir",
    label: "Avenir Next",
    family: '"Avenir Next", Avenir, "Segoe UI", sans-serif',
    description: "Geometric sans-serif",
  },
  {
    id: "menlo",
    label: "Menlo",
    family: "Menlo, Monaco, Consolas, monospace",
    description: "Classic macOS monospace",
  },
];

export function fontFamilyFor(id: FontId): string {
  return FONT_OPTIONS.find((opt) => opt.id === id)?.family ?? FONT_OPTIONS[0].family;
}

export const ThemeMode = Schema.Literals(["light", "dark"]);
export type ThemeMode = typeof ThemeMode.Type;

export const EventsTab = Schema.Literals(["search", "sql"]);
export type EventsTab = typeof EventsTab.Type;

export const EntityKind = Schema.Literals([
  "person",
  "project",
  "organization",
  "topic",
  "place",
  "account",
  "tool",
  "other",
]);
export type EntityKind = typeof EntityKind.Type;

export const ENTITY_KINDS: ReadonlyArray<EntityKind> = [
  "person",
  "project",
  "organization",
  "topic",
  "place",
  "account",
  "tool",
  "other",
];

export interface SyncStateRow {
  readonly source: string;
  readonly cursor: string | null;
  readonly last_synced_at: number;
  readonly last_count: number;
  readonly last_error: string | null;
}

export interface BucketCountRow {
  readonly source: string;
  readonly kind: string;
  readonly count: number;
}

export interface BucketStats {
  readonly total: number;
  readonly earliest: number | null;
  readonly latest: number | null;
  readonly counts: ReadonlyArray<BucketCountRow>;
  readonly sync_state: ReadonlyArray<SyncStateRow>;
}

export interface EventRecord {
  readonly id: number;
  readonly source: string;
  readonly kind: string;
  readonly external_id: string | null;
  readonly occurred_at: number;
  readonly ingested_at: number;
  readonly title: string;
  readonly body: string;
  readonly payload: unknown;
  readonly roles?: Record<string, number>;
}

export interface EntityRecord {
  readonly id: number;
  readonly kind: EntityKind;
  readonly name: string;
  readonly canonical_key: string;
  readonly aliases: ReadonlyArray<string>;
  readonly metadata: Record<string, unknown>;
  readonly summary: string;
  readonly created_at: number;
  readonly updated_at: number;
  readonly event_count: number;
  readonly open_commitments: number;
}

export interface EdgeRecord {
  readonly id: number;
  readonly from_entity_id: number;
  readonly to_entity_id: number;
  readonly relation: string;
  readonly confidence: number;
  readonly evidence_event_id: number | null;
  readonly notes: string;
  readonly created_at: number;
  readonly from_name?: string;
  readonly to_name?: string;
}

export interface CommitmentRecord {
  readonly id: number;
  readonly statement: string;
  readonly direction: "outbound" | "inbound" | "mutual";
  readonly counterparty_entity_id: number | null;
  readonly project_entity_id: number | null;
  readonly counterparty_name?: string | null;
  readonly project_name?: string | null;
  readonly due_at: number | null;
  readonly status: "open" | "done" | "cancelled" | "expired";
  readonly confidence: number;
  readonly source_event_id: number | null;
  readonly notes: string;
  readonly created_at: number;
  readonly updated_at: number;
}

export interface EntityDossier {
  readonly entity: EntityRecord;
  readonly outgoing_edges: ReadonlyArray<EdgeRecord>;
  readonly incoming_edges: ReadonlyArray<EdgeRecord>;
  readonly recent_events: ReadonlyArray<EventRecord>;
  readonly commitments: ReadonlyArray<CommitmentRecord>;
}

export interface DecisionRecord {
  readonly id: number;
  readonly action_type: string;
  readonly args: unknown;
  readonly rationale: string;
  readonly evidence_event_ids: ReadonlyArray<number>;
  readonly policy_version: string;
  readonly actor: string;
  readonly autonomy_tier: number;
  readonly status: "proposed" | "approved" | "executed" | "rejected" | "undone" | "failed";
  readonly result: unknown;
  readonly undo: unknown;
  readonly feedback: string;
  readonly created_at: number;
  readonly decided_at: number | null;
  readonly executed_at: number | null;
}

export interface DecisionStats {
  readonly summary: {
    readonly total: number;
    readonly proposed: number;
    readonly executed: number;
    readonly rejected: number;
    readonly undone: number;
    readonly failed: number;
    readonly approved: number;
    readonly approval_rate: number | null;
    readonly undo_rate: number | null;
  };
  readonly by_policy: ReadonlyArray<Record<string, unknown>>;
  readonly recent_feedback: ReadonlyArray<Record<string, unknown>>;
}

export interface AnalysisReport {
  readonly id: number;
  readonly kind: string;
  readonly period_start: number;
  readonly period_end: number;
  readonly title: string;
  readonly summary_md: string;
  readonly metrics_json: string;
  readonly model: string;
  readonly created_at: number;
}

export interface IntelOverview {
  readonly stats: BucketStats;
  readonly proposed: ReadonlyArray<DecisionRecord>;
  readonly recent_decisions: ReadonlyArray<DecisionRecord>;
  readonly decision_stats: DecisionStats;
  readonly commitments: ReadonlyArray<CommitmentRecord>;
  readonly entities: ReadonlyArray<EntityRecord>;
  readonly reports: ReadonlyArray<AnalysisReport>;
}

export interface SqlResult {
  readonly columns: ReadonlyArray<string>;
  readonly rows: ReadonlyArray<ReadonlyArray<unknown>>;
  readonly count: number;
  readonly truncated: boolean;
}

export interface ConnectorProvider {
  readonly provider: string;
  readonly name: string;
  readonly subtitle: string;
  readonly capabilities: ReadonlyArray<string>;
  readonly scopes: string;
  readonly redirect_uri: string;
  readonly docs_url: string;
  readonly env_client_id: string;
  readonly env_client_secret: string;
  readonly requires_client_secret: boolean;
  readonly supports_manual_token: boolean;
  readonly client_id: string;
  readonly has_client_id: boolean;
  readonly has_client_secret: boolean;
  readonly credentials_from_env: boolean;
  readonly configured: boolean;
  readonly connected: boolean;
  readonly status: "disconnected" | "pending" | "connected" | "error";
  readonly account_id: string;
  readonly account_label: string;
  readonly expires_at: number | null;
  readonly last_error: string | null;
  readonly updated_at: number | null;
  readonly event_count: number;
  readonly sync_state: SyncStateRow | null;
}

export interface ConnectorsState {
  readonly oauth_port: number;
  readonly providers: ReadonlyArray<ConnectorProvider>;
  readonly local_sync_state: ReadonlyArray<SyncStateRow>;
}

export interface OAuthStartResponse {
  readonly provider: string;
  readonly authorize_url: string;
  readonly browser_opened?: boolean;
  readonly redirect_uri: string;
  readonly state: string;
}

export function formatTime(seconds: number | null | undefined): string {
  if (seconds == null || !Number.isFinite(seconds)) return "Never";
  return new Date(seconds * 1000).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatShortDate(seconds: number | null | undefined): string {
  if (seconds == null || !Number.isFinite(seconds)) return "";
  return new Date(seconds * 1000).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  });
}

export function formatRate(rate: number | null | undefined): string {
  if (rate == null || !Number.isFinite(rate)) return "n/a";
  return `${Math.round(rate * 100)}%`;
}

export function snippet(text: string | null | undefined, max = 220): string {
  const clean = (text ?? "").trim().replace(/\s+/g, " ");
  return clean.length > max ? `${clean.slice(0, max - 1)}…` : clean;
}
