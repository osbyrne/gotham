import * as stylex from "@stylexjs/stylex";
import type { Html } from "effect/ui/html";
import { Message, type Model } from "../model";
import { styles } from "../styles";
import { FONT_OPTIONS } from "../types";
import { icon } from "../ui";

export function renderSettingsView(h: Html.H<Message>, model: Model) {
  const activeFont =
    FONT_OPTIONS.find((opt) => opt.id === model.font) ?? FONT_OPTIONS[0];

  return h.div.class(stylex.props(styles.workbench).className).children(
    h.section.class(stylex.props(styles.panel, styles.panelGrow).className).children(
      h.div.class(stylex.props(styles.panelHeader).className).children(
        h.h2.class(stylex.props(styles.panelTitle).className).children(
          icon(h, "settings", 13),
          "Settings · Typography",
        ),
        h.span.class(stylex.props(styles.faint).className).children(activeFont.label),
      ),

      h.div.class(stylex.props(styles.toolbarRow, styles.between).className).children(
        h.span
          .class(stylex.props(styles.muted).className)
          .children("Select a single typeface applied uniformly across the entire workspace."),
        h.select
          .class(stylex.props(styles.select).className)
          .attr("aria-label", "Application font")
          .value(model.font)
          .on("change", ({ value }) => {
            const match = FONT_OPTIONS.find((opt) => opt.id === value);
            return Message.SetFont({ font: match ? match.id : "system" });
          })
          .children(
            ...FONT_OPTIONS.map((opt) =>
              h.option.attr("value", opt.id).children(opt.label),
            ),
          ),
      ),

      h.div
        .attrs({ role: "radiogroup", "aria-label": "Font family" })
        .class(stylex.props(styles.flushList).className)
        .children(
          ...FONT_OPTIONS.map((opt) => {
            const selected = model.font === opt.id;
            return h.button
              .attr("type", "button")
              .attrs({
                role: "radio",
                "aria-checked": selected ? "true" : "false",
              })
              .class(
                stylex.props(styles.cardButton, selected && styles.cardButtonActive).className,
              )
              .style({ fontFamily: opt.family })
              .on("click", Message.SetFont({ font: opt.id }))
              .children(
                h.div.class(stylex.props(styles.between).className).children(
                  h.div.class(stylex.props(styles.row).className).children(
                    h.strong.children(opt.label),
                    h.span.class(stylex.props(styles.muted).className).children(opt.description),
                  ),
                  selected
                    ? h.span.class(stylex.props(styles.pill, styles.pillBlue).className).children("Active")
                    : null,
                ),
                h.span
                  .class(stylex.props(styles.faint).className)
                  .children("0123456789 · Bucket events · Tier-2 approvals · select * from event"),
              );
          }),
        ),
    ),
  );
}
