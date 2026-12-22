import * as stylex from "@stylexjs/stylex";
import type { Html } from "effect/ui/html";
import {
  Message,
  asEvidence,
  asOverview,
  type Model,
} from "../model";
import { styles } from "../styles";
import {
  formatRate,
  formatShortDate,
  formatTime,
  snippet,
  type DecisionRecord,
} from "../types";
import { icon, statusPillStyle } from "../ui";

function renderDecisionRow(
  h: Html.H<Message>,
  model: Model,
  decision: DecisionRecord,
  pending: boolean,
) {
  const isEvidenceOpen = model.evidenceForDecisionId === decision.id;
  const evidence = isEvidenceOpen ? asEvidence(model) : [];

  return h.article.class(stylex.props(styles.card).className).children(
    h.div.class(stylex.props(styles.between).className).children(
      h.div.class(stylex.props(styles.row).className).children(
        h.span.class(stylex.props(styles.faint).className).children(`#${decision.id}`),
        h.strong.children(decision.action_type),
        h.span.class(stylex.props(styles.pill, statusPillStyle(decision.status)).className).children(decision.status),
        h.span.class(stylex.props(styles.pill).className).children(`T${decision.autonomy_tier}`),
        h.span.class(stylex.props(styles.faint).className).children(`${decision.actor}/${decision.policy_version}`),
      ),
      h.span.class(stylex.props(styles.faint).className).children(formatTime(decision.created_at)),
    ),
    h.p.children(decision.rationale),
    pending
      ? h.pre.class(stylex.props(styles.codeBlock).className).children(snippet(JSON.stringify(decision.args ?? {}, null, 2), 360))
      : null,
    decision.feedback
      ? h.div.class(stylex.props(styles.muted).className).children(`Feedback: ${decision.feedback}`)
      : null,
    h.div.class(stylex.props(styles.between).className).children(
      h.div.class(stylex.props(styles.row).className).children(
        decision.evidence_event_ids.length > 0
          ? h.button
              .attr("type", "button")
              .class(stylex.props(styles.btn, styles.btnSmall).className)
              .on(
                "click",
                isEvidenceOpen
                  ? Message.CloseEvidence()
                  : Message.InspectEvidence({
                      decisionId: decision.id,
                      ids: [...decision.evidence_event_ids],
                    }),
              )
              .children(
                icon(h, "file-text", 12),
                isEvidenceOpen
                  ? "Hide evidence"
                  : `Evidence (${decision.evidence_event_ids.length})`,
              )
          : h.span.class(stylex.props(styles.faint).className).children("No linked evidence"),
      ),
      h.div.class(stylex.props(styles.row).className).children(
        pending
          ? h.button
              .attr("type", "button")
              .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
              .on("click", Message.ResolveDecision({ id: decision.id, op: "approve_decision" }))
              .children(icon(h, "check", 12), "Approve")
          : null,
        pending
          ? h.button
              .attr("type", "button")
              .class(stylex.props(styles.btn, styles.btnDanger, styles.btnSmall).className)
              .on("click", Message.ResolveDecision({ id: decision.id, op: "reject_decision" }))
              .children(icon(h, "x", 12), "Reject")
          : null,
        !pending && decision.status === "executed" && decision.undo != null
          ? h.button
              .attr("type", "button")
              .class(stylex.props(styles.btn, styles.btnSmall).className)
              .on("click", Message.ResolveDecision({ id: decision.id, op: "undo_decision" }))
              .children(icon(h, "undo-2", 12), "Undo")
          : null,
      ),
    ),
    isEvidenceOpen
      ? h.div.class(stylex.props(styles.stack).className).children(
          ...evidence.map((ev) =>
            h.div.class(stylex.props(styles.codeBlock).className).children(
              `#${ev.id} [${ev.source}/${ev.kind}] ${ev.title} (${formatTime(ev.occurred_at)})\n${snippet(ev.body, 260)}`,
            ),
          ),
        )
      : null,
  );
}

export function renderInboxView(h: Html.H<Message>, model: Model) {
  const overview = asOverview(model);
  if (!overview) {
    return h.div.class(stylex.props(styles.emptyState).className).children("Loading telemetry…");
  }

  const { stats, proposed, recent_decisions, decision_stats, commitments, entities, reports } =
    overview;
  const resolved = recent_decisions.filter((d) => d.status !== "proposed");
  const latestBrief = reports.find((r) => r.kind === "brief") ?? reports[0] ?? null;
  const distinctSources = new Set(stats.counts.map((c) => c.source)).size;

  return h.div.class(stylex.props(styles.workbench).className).children(
    // Full-bleed edge-to-edge telemetry strip
    h.section.class(stylex.props(styles.kpiGrid).className).children(
      h.div.class(stylex.props(styles.kpiCard).className).children(
        h.div.class(stylex.props(styles.kpiTopRow).className).children(
          h.span.class(stylex.props(styles.kpiLabel).className).children("Bucket Events"),
          h.span.class(stylex.props(styles.kpiHint).className).children(`${distinctSources} sources`),
        ),
        h.span.class(stylex.props(styles.kpiValue).className).children(String(stats.total)),
      ),
      h.div.class(stylex.props(styles.kpiCard).className).children(
        h.div.class(stylex.props(styles.kpiTopRow).className).children(
          h.span.class(stylex.props(styles.kpiLabel).className).children("Ontology Entities"),
          h.span.class(stylex.props(styles.kpiHint).className).children("Graph"),
        ),
        h.span.class(stylex.props(styles.kpiValue).className).children(String(entities.length)),
      ),
      h.div.class(stylex.props(styles.kpiCard).className).children(
        h.div.class(stylex.props(styles.kpiTopRow).className).children(
          h.span.class(stylex.props(styles.kpiLabel).className).children("Pending Approvals"),
          h.span
            .class(stylex.props(styles.kpiHint).className)
            .children(`Approval ${formatRate(decision_stats.summary.approval_rate)}`),
        ),
        h.span.class(stylex.props(styles.kpiValue).className).children(String(proposed.length)),
      ),
      h.div.class(stylex.props(styles.kpiCard).className).children(
        h.div.class(stylex.props(styles.kpiTopRow).className).children(
          h.span.class(stylex.props(styles.kpiLabel).className).children("Open Commitments"),
          h.span
            .class(stylex.props(styles.kpiHint).className)
            .children(`Undo ${formatRate(decision_stats.summary.undo_rate)}`),
        ),
        h.span.class(stylex.props(styles.kpiValue).className).children(String(commitments.length)),
      ),
    ),

    // Edge-to-edge 2-column tiled pane grid
    h.div.class(stylex.props(styles.twoCol).className).children(
      // Left pane column: Tier-2 Approvals + Audit Trail
      h.div.class(stylex.props(styles.paneCol).className).children(
        h.section.class(stylex.props(styles.panel).className).children(
          h.div.class(stylex.props(styles.panelHeader).className).children(
            h.h2.class(stylex.props(styles.panelTitle).className).children(
              icon(h, "shield-check", 13),
              "Tier-2 Approvals Queue",
            ),
            h.span
              .class(stylex.props(styles.pill, proposed.length > 0 && styles.pillAmber).className)
              .children(`${proposed.length} pending`),
          ),
          h.div.class(stylex.props(styles.toolbar).className).children(
            h.input
              .class(stylex.props(styles.input).className)
              .attrs({
                type: "text",
                "aria-label": "Decision feedback",
                placeholder: "Decision rationale / policy feedback attached to next approve, reject, or undo…",
              })
              .value(model.decisionFeedback)
              .on("input", ({ value }) => Message.UpdateDecisionFeedback({ value })),
          ),
          proposed.length > 0
            ? h.div.class(stylex.props(styles.flushList).className).children(
                ...proposed.map((d) => renderDecisionRow(h, model, d, true)),
              )
            : h.div
                .class(stylex.props(styles.emptyState).className)
                .children("No Tier-2 proposals pending."),
        ),

        h.section.class(stylex.props(styles.panel, styles.panelGrow).className).children(
          h.div.class(stylex.props(styles.panelHeader).className).children(
            h.h2.class(stylex.props(styles.panelTitle).className).children(
              icon(h, "clock", 13),
              "Decision Audit Trail",
            ),
            h.span
              .class(stylex.props(styles.faint).className)
              .children(`${decision_stats.summary.executed} executed · ${decision_stats.summary.undone} undone`),
          ),
          resolved.length > 0
            ? h.div.class(stylex.props(styles.flushList).className).children(
                ...resolved.slice(0, 16).map((d) => renderDecisionRow(h, model, d, false)),
              )
            : h.div.class(stylex.props(styles.emptyState).className).children("No resolved decisions logged."),
        ),
      ),

      // Right pane column: Commitments + Intelligence Brief
      h.div.class(stylex.props(styles.paneCol).className).children(
        h.section.class(stylex.props(styles.panel).className).children(
          h.div.class(stylex.props(styles.panelHeader).className).children(
            h.h2.class(stylex.props(styles.panelTitle).className).children(
              icon(h, "check", 13),
              "Open Commitments",
            ),
            h.button
              .attr("type", "button")
              .class(stylex.props(styles.btn, styles.btnSmall).className)
              .on("click", Message.ToggleNewCommitment())
              .children(icon(h, "plus", 12), model.showNewCommitment ? "Close" : "Add"),
          ),
          model.showNewCommitment
            ? h.form
                .class(stylex.props(styles.inlineForm).className)
                .on("submit", Message.SubmitNewCommitment())
                .children(
                  h.label.class(stylex.props(styles.fieldLabel).className).children(
                    "Statement",
                    h.input
                      .class(stylex.props(styles.input).className)
                      .attrs({ type: "text", required: "true", placeholder: "Send contract revision to Alice" })
                      .value(model.newCommitmentStatement)
                      .on("input", ({ value }) => Message.UpdateNewCommitmentStatement({ value })),
                  ),
                  h.div.class(stylex.props(styles.row).className).children(
                    h.label.class(stylex.props(styles.fieldLabel).className).children(
                      "Direction",
                      h.select
                        .class(stylex.props(styles.select).className)
                        .value(model.newCommitmentDirection)
                        .on("change", ({ value }) =>
                          Message.UpdateNewCommitmentDirection({
                            value:
                              value === "inbound" || value === "mutual" ? value : "outbound",
                          }),
                        )
                        .children(
                          h.option.attr("value", "outbound").children("Outbound (I promised)"),
                          h.option.attr("value", "inbound").children("Inbound (owed to me)"),
                          h.option.attr("value", "mutual").children("Mutual"),
                        ),
                    ),
                    h.label.class(stylex.props(styles.fieldLabel).className).children(
                      "Notes",
                      h.input
                        .class(stylex.props(styles.input).className)
                        .attrs({ type: "text", placeholder: "Context or deadline" })
                        .value(model.newCommitmentNotes)
                        .on("input", ({ value }) => Message.UpdateNewCommitmentNotes({ value })),
                    ),
                  ),
                  h.div.class(stylex.props(styles.row).className).children(
                    h.button
                      .attr("type", "submit")
                      .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
                      .children("Record"),
                  ),
                )
            : null,
          commitments.length > 0
            ? h.div.class(stylex.props(styles.flushList).className).children(
                ...commitments.map((c) =>
                  h.article.class(stylex.props(styles.card).className).children(
                    h.div.class(stylex.props(styles.between).className).children(
                      h.strong.children(c.statement),
                      h.span.class(stylex.props(styles.pill, styles.pillBlue).className).children(c.direction),
                    ),
                    h.div.class(stylex.props(styles.between).className).children(
                      h.div.class(stylex.props(styles.row).className).children(
                        c.counterparty_name
                          ? h.button
                              .attr("type", "button")
                              .class(stylex.props(styles.filterPill).className)
                              .on("click", Message.OpenEntityByName({ name: c.counterparty_name }))
                              .children(icon(h, "user", 11), c.counterparty_name)
                          : null,
                        c.project_name
                          ? h.button
                              .attr("type", "button")
                              .class(stylex.props(styles.filterPill).className)
                              .on("click", Message.OpenEntityByName({ name: c.project_name }))
                              .children(icon(h, "folder", 11), c.project_name)
                          : null,
                        c.due_at != null
                          ? h.span
                              .class(stylex.props(styles.faint).className)
                              .children(`Due ${formatShortDate(c.due_at)}`)
                          : null,
                      ),
                      h.div.class(stylex.props(styles.row).className).children(
                        h.button
                          .attr("type", "button")
                          .class(stylex.props(styles.btn, styles.btnSmall).className)
                          .on(
                            "click",
                            Message.UpdateCommitmentStatus({ id: c.id, status: "done" }),
                          )
                          .children("Done"),
                        h.button
                          .attr("type", "button")
                          .class(stylex.props(styles.btn, styles.btnGhost, styles.btnSmall).className)
                          .on(
                            "click",
                            Message.UpdateCommitmentStatus({ id: c.id, status: "cancelled" }),
                          )
                          .children("Cancel"),
                      ),
                    ),
                  ),
                ),
              )
            : h.div.class(stylex.props(styles.emptyState).className).children("No open commitments tracked."),
        ),

        h.section.class(stylex.props(styles.panel, styles.panelGrow).className).children(
          h.div.class(stylex.props(styles.panelHeader).className).children(
            h.h2.class(stylex.props(styles.panelTitle).className).children(
              icon(h, "sparkles", 13),
              "Intelligence Brief",
            ),
            h.div.class(stylex.props(styles.row).className).children(
              ...[1, 7, 30].map((d) =>
                h.button
                  .attr("type", "button")
                  .class(stylex.props(styles.filterPill, model.briefDays === d && styles.filterPillActive).className)
                  .on("click", Message.SetBriefDays({ days: d }))
                  .children(`${d}d`),
              ),
              h.button
                .attr("type", "button")
                .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
                .on("click", Message.GenerateBrief())
                .children("Generate"),
            ),
          ),
          latestBrief
            ? h.div.class(stylex.props(styles.flushList).className).children(
                h.div.class(stylex.props(styles.toolbarRow, styles.between).className).children(
                  h.strong.children(latestBrief.title),
                  h.span.class(stylex.props(styles.faint).className).children(formatTime(latestBrief.created_at)),
                ),
                h.pre
                  .class(stylex.props(styles.briefBody).className)
                  .children(latestBrief.summary_md.replace(/^# .*\n+/, "")),
              )
            : h.div
                .class(stylex.props(styles.emptyState).className)
                .children("No brief generated yet. Select a window and click Generate."),
        ),
      ),
    ),
  );
}
