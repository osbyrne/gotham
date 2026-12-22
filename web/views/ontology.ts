import * as stylex from "@stylexjs/stylex";
import type { Html } from "effect/ui/html";
import {
  Message,
  asDossier,
  asEntities,
  type Model,
} from "../model";
import { styles } from "../styles";
import {
  ENTITY_KINDS,
  formatShortDate,
  formatTime,
  snippet,
  type EntityDossier,
  type EntityKind,
} from "../types";
import { entityKindGlyph, entityKindPillStyle, icon, statusPillStyle } from "../ui";

interface GraphNode {
  readonly id: number;
  readonly name: string;
  readonly relation: string;
  readonly direction: "out" | "in";
}

function renderRelationshipGraph(h: Html.H<Message>, dossier: EntityDossier) {
  const neighbors: Array<GraphNode> = [];
  const seen = new Set<string>();
  for (const edge of dossier.outgoing_edges) {
    const key = `out:${edge.to_entity_id}:${edge.relation}`;
    if (!seen.has(key)) {
      seen.add(key);
      neighbors.push({
        id: edge.to_entity_id,
        name: edge.to_name ?? `#${edge.to_entity_id}`,
        relation: edge.relation,
        direction: "out",
      });
    }
  }
  for (const edge of dossier.incoming_edges) {
    const key = `in:${edge.from_entity_id}:${edge.relation}`;
    if (!seen.has(key)) {
      seen.add(key);
      neighbors.push({
        id: edge.from_entity_id,
        name: edge.from_name ?? `#${edge.from_entity_id}`,
        relation: edge.relation,
        direction: "in",
      });
    }
  }

  const width = 720;
  const height = 264;
  const cxCenter = width / 2;
  const cyCenter = height / 2;
  const rx = 240;
  const ry = 94;
  const visible = neighbors.slice(0, 12);

  return h.div.class(stylex.props(styles.graphFrame).className).children(
    h.svg
      .attrs({
        viewBox: `0 0 ${width} ${height}`,
        width: "100%",
        height: String(height),
        role: "img",
        "aria-label": `Relationship graph for ${dossier.entity.name}`,
      })
      .children(
        // Subtle tactical reticle crosshairs
        h.line.attrs({
          x1: "0",
          y1: String(cyCenter),
          x2: String(width),
          y2: String(cyCenter),
          stroke: "currentColor",
          "stroke-width": "0.5",
          opacity: "0.08",
        }),
        h.line.attrs({
          x1: String(cxCenter),
          y1: "0",
          x2: String(cxCenter),
          y2: String(height),
          stroke: "currentColor",
          "stroke-width": "0.5",
          opacity: "0.08",
        }),

        // Edges and relation labels
        ...visible.map((node, index) => {
          const angle = (Math.PI * 2 * index) / Math.max(visible.length, 1) - Math.PI / 2;
          const nx = Math.round(cxCenter + Math.cos(angle) * rx);
          const ny = Math.round(cyCenter + Math.sin(angle) * ry);
          const mx = Math.round((cxCenter + nx) / 2);
          const my = Math.round((cyCenter + ny) / 2);
          return h.g.children(
            h.line.attrs({
              x1: String(cxCenter),
              y1: String(cyCenter),
              x2: String(nx),
              y2: String(ny),
              stroke: node.direction === "out" ? "#1d4ed8" : "#6d28d9",
              "stroke-width": "1.2",
              "stroke-dasharray": node.direction === "in" ? "3 3" : "",
              opacity: "0.75",
            }),
            h.svgText
              .attrs({
                x: String(mx),
                y: String(my - 4),
                "text-anchor": "middle",
                fill: "currentColor",
                stroke: "none",
                "font-size": "9.5",
                opacity: "0.7",
              })
              .children(snippet(node.relation, 18)),
          );
        }),

        // Neighbor nodes (sharp angular blocks)
        ...visible.map((node, index) => {
          const angle = (Math.PI * 2 * index) / Math.max(visible.length, 1) - Math.PI / 2;
          const nx = Math.round(cxCenter + Math.cos(angle) * rx);
          const ny = Math.round(cyCenter + Math.sin(angle) * ry);
          const label = snippet(node.name, 16);
          const boxW = Math.max(92, Math.min(150, label.length * 7 + 20));
          return h.g
            .style({ cursor: "pointer" })
            .on("click", Message.SelectEntity({ id: node.id }))
            .children(
              h.rect.attrs({
                x: String(nx - boxW / 2),
                y: String(ny - 13),
                width: String(boxW),
                height: "26",
                rx: "1",
                fill: node.direction === "out" ? "#0f172a" : "#2e1065",
                stroke: node.direction === "out" ? "#3b82f6" : "#a78bfa",
                "stroke-width": "1.2",
              }),
              h.svgText
                .attrs({
                  x: String(nx),
                  y: String(ny + 3.5),
                  "text-anchor": "middle",
                  fill: "#f8fafc",
                  stroke: "none",
                  "font-size": "10.5",
                  "font-weight": "600",
                })
                .children(label),
            );
        }),

        // Center focal entity node
        h.g.children(
          h.rect.attrs({
            x: String(cxCenter - 88),
            y: String(cyCenter - 21),
            width: "176",
            height: "42",
            rx: "1",
            fill: "#09090b",
            stroke: "#1d4ed8",
            "stroke-width": "2",
          }),
          h.svgText
            .attrs({
              x: String(cxCenter),
              y: String(cyCenter - 2),
              "text-anchor": "middle",
              fill: "#fafafa",
              stroke: "none",
              "font-size": "11.5",
              "font-weight": "700",
            })
            .children(snippet(dossier.entity.name, 20)),
          h.svgText
            .attrs({
              x: String(cxCenter),
              y: String(cyCenter + 12),
              "text-anchor": "middle",
              fill: "#94a3b8",
              stroke: "none",
              "font-size": "9.5",
            })
            .children(dossier.entity.kind),
        ),
      ),
  );
}

export function renderOntologyView(h: Html.H<Message>, model: Model) {
  const entities = asEntities(model);
  const dossier = asDossier(model);

  return h.div.class(stylex.props(styles.ontologySplit).className).children(
    // Left pane: Full-height Entity Directory
    h.section.class(stylex.props(styles.panel).className).children(
      h.div.class(stylex.props(styles.panelHeader).className).children(
        h.h2.class(stylex.props(styles.panelTitle).className).children(
          icon(h, "network", 13),
          `Directory (${entities.length})`,
        ),
        h.button
          .attr("type", "button")
          .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
          .on("click", Message.ToggleNewEntity())
          .children(icon(h, "plus", 12), model.showNewEntity ? "Close" : "New"),
      ),

      model.showNewEntity
        ? h.form
            .class(stylex.props(styles.inlineForm).className)
            .on("submit", Message.SubmitNewEntity())
            .children(
              h.label.class(stylex.props(styles.fieldLabel).className).children(
                "Kind",
                h.select
                  .class(stylex.props(styles.select).className)
                  .value(model.newEntityKind)
                  .on("change", ({ value }) =>
                    Message.UpdateNewEntityKind({
                      kind: (ENTITY_KINDS.includes(value as EntityKind)
                        ? value
                        : "other") as EntityKind,
                    }),
                  )
                  .children(
                    ...ENTITY_KINDS.map((k) => h.option.attr("value", k).children(k)),
                  ),
              ),
              h.label.class(stylex.props(styles.fieldLabel).className).children(
                "Name",
                h.input
                  .class(stylex.props(styles.input).className)
                  .attrs({ type: "text", required: "true", placeholder: "e.g. Alice Martin" })
                  .value(model.newEntityName)
                  .on("input", ({ value }) => Message.UpdateNewEntityName({ value })),
              ),
              h.label.class(stylex.props(styles.fieldLabel).className).children(
                "Aliases (comma separated)",
                h.input
                  .class(stylex.props(styles.input).className)
                  .attrs({ type: "text", placeholder: "alice@acme.io, @alice" })
                  .value(model.newEntityAliases)
                  .on("input", ({ value }) => Message.UpdateNewEntityAliases({ value })),
              ),
              h.label.class(stylex.props(styles.fieldLabel).className).children(
                "Summary",
                h.input
                  .class(stylex.props(styles.input).className)
                  .attrs({ type: "text", placeholder: "Role, context, or description" })
                  .value(model.newEntitySummary)
                  .on("input", ({ value }) => Message.UpdateNewEntitySummary({ value })),
              ),
              h.button
                .attr("type", "submit")
                .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
                .children("Save entity"),
            )
        : null,

      h.div.class(stylex.props(styles.toolbar).className).children(
        h.input
          .class(stylex.props(styles.input).className)
          .attrs({
            type: "search",
            placeholder: "Filter name, alias, summary…",
            "aria-label": "Filter entities",
          })
          .value(model.entityFilterQuery)
          .on("input", ({ value }) => Message.SetEntityFilterQuery({ query: value })),
        h.div.class(stylex.props(styles.row).className).children(
          h.button
            .attr("type", "button")
            .class(
              stylex.props(styles.filterPill, model.entityFilterKind === "" && styles.filterPillActive).className,
            )
            .on("click", Message.SetEntityFilterKind({ kind: "" }))
            .children("All"),
          ...(["person", "project", "organization", "tool", "topic"] as const).map((k) =>
            h.button
              .attr("type", "button")
              .class(stylex.props(styles.filterPill, model.entityFilterKind === k && styles.filterPillActive).className)
              .on("click", Message.SetEntityFilterKind({ kind: k }))
              .children(k),
          ),
        ),
      ),

      entities.length > 0
        ? h.div.class(stylex.props(styles.entityListScroll).className).children(
            ...entities.map((ent) =>
              h.button
                .attr("type", "button")
                .class(
                  stylex.props(
                    styles.cardButton,
                    model.selectedEntityId === ent.id && styles.cardButtonActive,
                  ).className,
                )
                .on("click", Message.SelectEntity({ id: ent.id }))
                .children(
                  h.div.class(stylex.props(styles.between).className).children(
                    h.span
                      .class(stylex.props(styles.row).className)
                      .children(icon(h, entityKindGlyph(ent.kind), 13), h.strong.children(ent.name)),
                    h.span
                      .class(stylex.props(styles.pill, entityKindPillStyle(ent.kind)).className)
                      .children(ent.kind),
                  ),
                  ent.summary
                    ? h.span.class(stylex.props(styles.muted).className).children(snippet(ent.summary, 80))
                    : null,
                  h.span
                    .class(stylex.props(styles.faint).className)
                    .children(`${ent.event_count} events · ${ent.open_commitments} commitments`),
                ),
            ),
          )
        : h.div
            .class(stylex.props(styles.emptyState).className)
            .children("No entities matched."),
    ),

    // Right pane: Full-bleed Entity Dossier
    dossier
      ? h.div.class(stylex.props(styles.paneCol).className).children(
          h.section.class(stylex.props(styles.panel).className).children(
            h.div.class(stylex.props(styles.panelHeader).className).children(
              h.div.class(stylex.props(styles.row).className).children(
                icon(h, entityKindGlyph(dossier.entity.kind), 14),
                h.h2.class(stylex.props(styles.pageTitle).className).children(dossier.entity.name),
                h.span
                  .class(stylex.props(styles.pill, entityKindPillStyle(dossier.entity.kind)).className)
                  .children(dossier.entity.kind),
              ),
              h.span
                .class(stylex.props(styles.faint).className)
                .children(`Updated ${formatTime(dossier.entity.updated_at)}`),
            ),
            h.div.class(stylex.props(styles.toolbar).className).children(
              h.span.class(stylex.props(styles.faint).className).children(
                `Key: ${dossier.entity.canonical_key} · ${dossier.entity.event_count} events · ${dossier.entity.open_commitments} open commitments`,
              ),
              dossier.entity.summary ? h.p.children(dossier.entity.summary) : null,
              dossier.entity.aliases.length > 0
                ? h.div.class(stylex.props(styles.row).className).children(
                    h.span.class(stylex.props(styles.faint).className).children("Aliases:"),
                    ...dossier.entity.aliases.map((a) =>
                      h.span.class(stylex.props(styles.pill).className).children(a),
                    ),
                  )
                : null,
            ),

            // Full-bleed Link Analysis Graph
            h.div.class(stylex.props(styles.panelHeader).className).children(
              h.span.class(stylex.props(styles.panelTitle).className).children("Link Analysis Graph"),
              h.span
                .class(stylex.props(styles.faint).className)
                .children("Blue: outgoing · Purple: incoming · Click a node to pivot"),
            ),
            renderRelationshipGraph(h, dossier),

            // Inline Relationship Linker
            h.form
              .class(stylex.props(styles.toolbarRow).className)
              .on("submit", Message.SubmitLinkEntities())
              .children(
                h.input
                  .class(stylex.props(styles.input).className)
                  .style({ flex: "1 1 140px" })
                  .attrs({
                    type: "text",
                    required: "true",
                    placeholder: "Relation (works_at / owns)",
                    "aria-label": "Relation",
                  })
                  .value(model.linkRelation)
                  .on("input", ({ value }) => Message.UpdateLinkRelation({ value })),
                h.select
                  .class(stylex.props(styles.select).className)
                  .style({ flex: "1 1 160px" })
                  .attr("aria-label", "Target entity")
                  .value(model.linkTargetId)
                  .on("change", ({ value }) => Message.UpdateLinkTarget({ value }))
                  .children(
                    h.option.attr("value", "").children("Target entity…"),
                    ...entities
                      .filter((e) => e.id !== dossier.entity.id)
                      .map((e) =>
                        h.option.attr("value", String(e.id)).children(`${e.name} (${e.kind})`),
                      ),
                  ),
                h.input
                  .class(stylex.props(styles.input).className)
                  .style({ flex: "1 1 160px" })
                  .attrs({ type: "text", placeholder: "Notes (optional)", "aria-label": "Link notes" })
                  .value(model.linkNotes)
                  .on("input", ({ value }) => Message.UpdateLinkNotes({ value })),
                h.button
                  .attr("type", "submit")
                  .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
                  .children(icon(h, "link", 12), "Link"),
              ),
          ),

          // 2-column hairline split: Edges | Commitments
          h.div.class(stylex.props(styles.twoCol).className).children(
            h.section.class(stylex.props(styles.panel).className).children(
              h.div.class(stylex.props(styles.panelHeader).className).children(
                h.h3.class(stylex.props(styles.panelTitle).className).children(
                  icon(h, "link", 13),
                  `Relationships (${dossier.outgoing_edges.length + dossier.incoming_edges.length})`,
                ),
              ),
              dossier.outgoing_edges.length + dossier.incoming_edges.length > 0
                ? h.div.class(stylex.props(styles.flushList).className).children(
                    ...dossier.outgoing_edges.map((edge) =>
                      h.div.class(stylex.props(styles.card).className).children(
                        h.div.class(stylex.props(styles.between).className).children(
                          h.div.class(stylex.props(styles.row).className).children(
                            h.span.class(stylex.props(styles.pill, styles.pillBlue).className).children(edge.relation),
                            icon(h, "arrow-right", 12),
                            h.button
                              .attr("type", "button")
                              .class(stylex.props(styles.filterPill).className)
                              .on("click", Message.SelectEntity({ id: edge.to_entity_id }))
                              .children(edge.to_name ?? `#${edge.to_entity_id}`),
                          ),
                          h.span
                            .class(stylex.props(styles.faint).className)
                            .children(`${Math.round(edge.confidence * 100)}%`),
                        ),
                        edge.notes ? h.span.class(stylex.props(styles.faint).className).children(edge.notes) : null,
                      ),
                    ),
                    ...dossier.incoming_edges.map((edge) =>
                      h.div.class(stylex.props(styles.card).className).children(
                        h.div.class(stylex.props(styles.between).className).children(
                          h.div.class(stylex.props(styles.row).className).children(
                            h.button
                              .attr("type", "button")
                              .class(stylex.props(styles.filterPill).className)
                              .on("click", Message.SelectEntity({ id: edge.from_entity_id }))
                              .children(edge.from_name ?? `#${edge.from_entity_id}`),
                            icon(h, "arrow-right", 12),
                            h.span.class(stylex.props(styles.pill, styles.pillPurple).className).children(edge.relation),
                          ),
                          h.span
                            .class(stylex.props(styles.faint).className)
                            .children(`${Math.round(edge.confidence * 100)}%`),
                        ),
                        edge.notes ? h.span.class(stylex.props(styles.faint).className).children(edge.notes) : null,
                      ),
                    ),
                  )
                : h.div.class(stylex.props(styles.emptyState).className).children("No relationships linked."),
            ),

            h.section.class(stylex.props(styles.panel).className).children(
              h.div.class(stylex.props(styles.panelHeader).className).children(
                h.h3.class(stylex.props(styles.panelTitle).className).children(
                  icon(h, "check", 13),
                  `Commitments (${dossier.commitments.length})`,
                ),
              ),
              dossier.commitments.length > 0
                ? h.div.class(stylex.props(styles.flushList).className).children(
                    ...dossier.commitments.map((c) =>
                      h.div.class(stylex.props(styles.card).className).children(
                        h.div.class(stylex.props(styles.between).className).children(
                          h.strong.children(c.statement),
                          h.span.class(stylex.props(styles.pill, statusPillStyle(c.status)).className).children(c.status),
                        ),
                        h.span.class(stylex.props(styles.faint).className).children(
                          [
                            c.direction,
                            c.due_at ? `Due ${formatShortDate(c.due_at)}` : "",
                            c.notes,
                          ]
                            .filter(Boolean)
                            .join(" · "),
                        ),
                      ),
                    ),
                  )
                : h.div.class(stylex.props(styles.emptyState).className).children("No commitments linked."),
            ),
          ),

          // Linked Events Timeline
          h.section.class(stylex.props(styles.panel, styles.panelGrow).className).children(
            h.div.class(stylex.props(styles.panelHeader).className).children(
              h.h3.class(stylex.props(styles.panelTitle).className).children(
                icon(h, "clock", 13),
                `Linked Events Timeline (${dossier.recent_events.length})`,
              ),
            ),
            dossier.recent_events.length > 0
              ? h.div.class(stylex.props(styles.flushList).className).children(
                  ...dossier.recent_events.map((ev) =>
                    h.article.class(stylex.props(styles.card).className).children(
                      h.div.class(stylex.props(styles.between).className).children(
                        h.div.class(stylex.props(styles.row).className).children(
                          h.span.class(stylex.props(styles.pill, styles.pillBlue).className).children(ev.source),
                          h.span.class(stylex.props(styles.pill).className).children(ev.kind),
                          ...Object.keys(ev.roles ?? {}).map((r) =>
                            h.span.class(stylex.props(styles.pill, styles.pillPurple).className).children(r),
                          ),
                          h.strong.children(ev.title || "(Untitled)"),
                        ),
                        h.span.class(stylex.props(styles.faint).className).children(formatTime(ev.occurred_at)),
                      ),
                      ev.body
                        ? h.p.class(stylex.props(styles.muted).className).children(snippet(ev.body, 220))
                        : null,
                    ),
                  ),
                )
              : h.div.class(stylex.props(styles.emptyState).className).children("No linked events."),
          ),
        )
      : h.section.class(stylex.props(styles.panel, styles.panelGrow).className).children(
          h.div
            .class(stylex.props(styles.emptyState).className)
            .children("Select an entity from the directory to inspect its dossier."),
        ),
  );
}
