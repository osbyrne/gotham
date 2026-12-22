import * as stylex from "@stylexjs/stylex";
import type { Html } from "effect/ui/html";
import {
  DEFAULT_SQL,
  Message,
  asEvents,
  asOverview,
  asSqlResult,
  type Model,
} from "../model";
import { styles } from "../styles";
import { formatTime, snippet } from "../types";
import { icon } from "../ui";

const SQL_PRESETS: ReadonlyArray<{ readonly label: string; readonly sql: string }> = [
  {
    label: "Events by source",
    sql: DEFAULT_SQL,
  },
  {
    label: "Top entities",
    sql: "SELECT e.kind, e.name, count(DISTINCT l.event_id) AS events\nFROM entity e\nLEFT JOIN event_entity l ON l.entity_id = e.id\nGROUP BY e.id\nORDER BY events DESC, e.name\nLIMIT 50",
  },
  {
    label: "Open commitments",
    sql: "SELECT c.id, c.direction, c.statement, p.name AS counterparty, pr.name AS project,\n       datetime(c.due_at,'unixepoch','localtime') AS due\nFROM commitment c\nLEFT JOIN entity p ON p.id = c.counterparty_entity_id\nLEFT JOIN entity pr ON pr.id = c.project_entity_id\nWHERE c.status = 'open'\nORDER BY c.due_at ASC NULLS LAST",
  },
  {
    label: "Recent OAuth events",
    sql: "SELECT id, source, kind, title, datetime(occurred_at,'unixepoch','localtime') AS occurred\nFROM event\nWHERE source IN ('google_gmail','google_calendar','google_tasks','github','slack','notion','linear')\nORDER BY occurred_at DESC\nLIMIT 50",
  },
  {
    label: "Decision audit",
    sql: "SELECT id, action_type, autonomy_tier, status, actor, policy_version, rationale\nFROM decision_action\nORDER BY created_at DESC\nLIMIT 40",
  },
];

export function renderEventsView(h: Html.H<Message>, model: Model) {
  const overview = asOverview(model);
  const sources = Array.from(
    new Set((overview?.stats.counts ?? []).map((c) => c.source)),
  ).sort();
  const events = asEvents(model);
  const sqlResult = asSqlResult(model);

  return h.div.class(stylex.props(styles.workbench).className).children(
    // Flush edge-to-edge mode tab bar
    h.div.class(stylex.props(styles.modeTabs).className).children(
      h.div.class(stylex.props(styles.modeTabGroup).className).children(
        h.button
          .attr("type", "button")
          .class(
            stylex.props(styles.modeTab, model.eventsTab === "search" && styles.modeTabActive).className,
          )
          .on("click", Message.SetEventsTab({ tab: "search" }))
          .children(icon(h, "search", 13), "FTS5 Search & Timeline"),
        h.button
          .attr("type", "button")
          .class(stylex.props(styles.modeTab, model.eventsTab === "sql" && styles.modeTabActive).className)
          .on("click", Message.SetEventsTab({ tab: "sql" }))
          .children(icon(h, "terminal", 13), "Read-Only SQL Workbench"),
      ),
      h.span
        .class(stylex.props(styles.faint).className)
        .children(
          model.eventsTab === "search"
            ? `${events.length} matching events`
            : "SQLite read-only · max 200 rows",
        ),
    ),

    model.eventsTab === "search"
      ? h.section.class(stylex.props(styles.panel, styles.panelGrow).className).children(
          h.form
            .class(stylex.props(styles.toolbarRow).className)
            .on("submit", Message.RunSearch())
            .children(
              h.input
                .class(stylex.props(styles.input).className)
                .style({ flex: "2 1 240px" })
                .attrs({
                  type: "search",
                  placeholder: "FTS5 query across emails, calendar, Slack, GitHub, Notion, Linear, local logs…",
                  "aria-label": "Search events",
                })
                .value(model.searchQuery)
                .on("input", ({ value }) => Message.UpdateSearchQuery({ value })),
              h.select
                .class(stylex.props(styles.select).className)
                .attr("aria-label", "Filter by source")
                .value(model.searchSource)
                .on("change", ({ value }) => Message.UpdateSearchSource({ value }))
                .children(
                  h.option.attr("value", "").children("All sources"),
                  ...sources.map((s) => h.option.attr("value", s).children(s)),
                ),
              h.input
                .class(stylex.props(styles.input).className)
                .style({ flex: "0 1 130px" })
                .attrs({ type: "text", placeholder: "Kind", "aria-label": "Event kind" })
                .value(model.searchKind)
                .on("input", ({ value }) => Message.UpdateSearchKind({ value })),
              h.select
                .class(stylex.props(styles.select).className)
                .attr("aria-label", "Time window")
                .value(model.searchWindowDays)
                .on("change", ({ value }) => Message.UpdateSearchWindow({ value }))
                .children(
                  h.option.attr("value", "1").children("Last 24h"),
                  h.option.attr("value", "7").children("Last 7d"),
                  h.option.attr("value", "30").children("Last 30d"),
                  h.option.attr("value", "90").children("Last 90d"),
                  h.option.attr("value", "0").children("All time"),
                ),
              h.button
                .attr("type", "submit")
                .class(stylex.props(styles.btn, styles.btnPrimary).className)
                .children(icon(h, "search", 12), "Search"),
            ),
          events.length > 0
            ? h.div.class(stylex.props(styles.flushList).className).children(
                ...events.map((ev) => {
                  const expanded = model.expandedEventId === ev.id;
                  return h.article.class(stylex.props(styles.card).className).children(
                    h.div.class(stylex.props(styles.between).className).children(
                      h.div.class(stylex.props(styles.row).className).children(
                        h.span.class(stylex.props(styles.faint).className).children(`#${ev.id}`),
                        h.span.class(stylex.props(styles.pill, styles.pillBlue).className).children(ev.source),
                        h.span.class(stylex.props(styles.pill).className).children(ev.kind),
                        h.strong.children(ev.title || "(Untitled event)"),
                      ),
                      h.div.class(stylex.props(styles.row).className).children(
                        h.span.class(stylex.props(styles.faint).className).children(formatTime(ev.occurred_at)),
                        h.button
                          .attr("type", "button")
                          .class(stylex.props(styles.btn, styles.btnGhost, styles.btnSmall).className)
                          .on("click", Message.ToggleExpandEvent({ id: ev.id }))
                          .children(expanded ? "Hide JSON" : "JSON"),
                      ),
                    ),
                    ev.body
                      ? h.p.class(stylex.props(styles.muted).className).children(expanded ? ev.body : snippet(ev.body, 280))
                      : null,
                    expanded
                      ? h.pre
                          .class(stylex.props(styles.codeBlock).className)
                          .children(JSON.stringify(ev.payload ?? {}, null, 2))
                      : null,
                  );
                }),
              )
            : h.div
                .class(stylex.props(styles.emptyState).className)
                .children("No events matched. Widen the time window or sync sources."),
        )
      : h.section.class(stylex.props(styles.panel, styles.panelGrow).className).children(
          h.div.class(stylex.props(styles.toolbarRow).className).children(
            ...SQL_PRESETS.map((preset) =>
              h.button
                .attr("type", "button")
                .class(stylex.props(styles.filterPill).className)
                .on("click", Message.UseSqlPreset({ sql: preset.sql }))
                .children(preset.label),
            ),
          ),
          h.form
            .class(stylex.props(styles.flushList).className)
            .on("submit", Message.RunSql())
            .children(
              h.textarea
                .class(stylex.props(styles.textarea).className)
                .attr("aria-label", "SQL query")
                .value(model.sqlQuery)
                .on("input", ({ value }) => Message.UpdateSqlQuery({ value })),
              h.div.class(stylex.props(styles.toolbarRow, styles.between).className).children(
                h.span
                  .class(stylex.props(styles.faint).className)
                  .children("Read-only SQLite connection (query_only=on)"),
                h.button
                  .attr("type", "submit")
                  .class(stylex.props(styles.btn, styles.btnPrimary).className)
                  .children(icon(h, "terminal", 12), "Execute SQL"),
              ),
            ),
          model.sqlError
            ? h.div.class(stylex.props(styles.banner, styles.bannerError).className).children(model.sqlError)
            : null,
          sqlResult
            ? h.div.class(stylex.props(styles.flushList).className).children(
                h.div.class(stylex.props(styles.panelHeader).className).children(
                  h.span.class(stylex.props(styles.panelTitle).className).children("Result Set"),
                  h.span.class(stylex.props(styles.faint).className).children(
                    `${sqlResult.count} row${sqlResult.count === 1 ? "" : "s"}${sqlResult.truncated ? " (truncated)" : ""}`,
                  ),
                ),
                h.div.class(stylex.props(styles.tableWrap).className).children(
                  h.table.class(stylex.props(styles.table).className).children(
                    h.thead.children(
                      h.tr.children(
                        ...sqlResult.columns.map((col) =>
                          h.th.class(stylex.props(styles.th).className).children(col),
                        ),
                      ),
                    ),
                    h.tbody.children(
                      ...sqlResult.rows.map((row) =>
                        h.tr.children(
                          ...row.map((cell) =>
                            h.td
                              .class(stylex.props(styles.td).className)
                              .children(
                                cell === null || cell === undefined
                                  ? "NULL"
                                  : typeof cell === "object"
                                    ? JSON.stringify(cell)
                                    : String(cell),
                              ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              )
            : null,
        ),
  );
}
