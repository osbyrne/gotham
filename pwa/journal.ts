import * as stylex from "@stylexjs/stylex";
import { Effect, Layer, Schema } from "effect";
import { BrowserHost, Html } from "effect/ui/html";

const styles = stylex.create({
  tabs: {
    display: "flex",
    gap: 10,
    backgroundColor: "var(--soft)",
    borderRadius: 14,
    padding: 5,
  },
  tab: {
    flexGrow: 1,
    flexBasis: 0,
    borderWidth: 0,
    backgroundColor: "transparent",
  },
  selected: { backgroundColor: "CanvasText", color: "Canvas" },
  entry: {
    display: "flex",
    alignItems: "center",
    gap: 10,
    flexWrap: "wrap",
    paddingBlock: 16,
    borderTop: "1px solid var(--line)",
  },
  detail: {
    flexGrow: 1,
    flexBasis: 0,
    minWidth: 120,
    overflowWrap: "anywhere",
    lineHeight: 1.45,
  },
  action: { fontSize: 14, padding: 8 },
  photo: { borderWidth: 0, padding: 0 },
  image: { width: 68, height: 68, objectFit: "cover", borderRadius: 10 },
});
const Tabs = Html.component({
  name: "JournalTabs",
  props: Schema.Struct({ current: Schema.String }),
  model: Schema.Struct({}),
  message: Schema.Never,
}).make({
  init: () => ({}),
  update: ($) => $.model,
  view: (h) =>
    h.nav
      .class(stylex.props(styles.tabs).className)
      .attr("aria-label", "Entry type")
      .children(
        ...["Meal", "Activity", "Sleep"].map((kind) => {
          const selected = kind === h.props.current;
          return h.button
            .class(
              stylex.props(styles.tab, selected && styles.selected).className,
            )
            .attr("aria-pressed", selected ? "true" : "false")
            .children(kind);
        }),
      ),
});
const Row = Schema.Struct({
  id: Schema.String,
  title: Schema.String,
  subtitle: Schema.String,
  photo: Schema.String,
  running: Schema.Boolean,
});
const History = Html.component({
  name: "JournalHistory",
  props: Schema.Struct({ rows: Schema.Array(Row) }),
  model: Schema.Struct({}),
  message: Schema.Never,
}).make({
  init: () => ({}),
  update: ($) => $.model,
  view: (h) =>
    h.props.rows.length
      ? h.section(
          ...h.props.rows.map((row) => {
            const action = (label: string) =>
              h.button
                .class(stylex.props(styles.action).className)
                .attr("data-action", label)
                .children(label);
            return h.article
              .class(stylex.props(styles.entry).className)
              .attr("data-id", row.id)
              .children(
                row.photo
                  ? h.button
                      .class("thumbnail", stylex.props(styles.photo).className)
                      .attr("data-action", "View")
                      .children(
                        h.img
                          .class(stylex.props(styles.image).className)
                          .attrs({
                            src: row.photo,
                            alt: row.title,
                            loading: "lazy",
                          }),
                      )
                  : "",
                h.div
                  .class(stylex.props(styles.detail).className)
                  .children(h.strong(row.title), h.br, h.small(row.subtitle)),
                row.running ? h.span(action("Stop")) : "",
                action("Delete"),
              );
          }),
        )
      : h.p("No entries yet."),
});
Effect.runFork(
  Layer.launch(
    Layer.merge(
      BrowserHost.defineElement("journal-tabs", Tabs, {
        shadow: false,
        props: { current: "Meal" },
      }),
      BrowserHost.defineElement("journal-history", History, {
        shadow: false,
        props: { rows: [] },
      }),
    ),
  ),
);
