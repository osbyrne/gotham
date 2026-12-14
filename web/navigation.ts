import { isTauri } from "@tauri-apps/api/core";
import * as stylex from "@stylexjs/stylex";
import { Effect, Layer, Schema } from "effect";
import { BrowserHost, Html } from "effect/ui/html";

export const colors = [
  "#d18b46",
  "#648ccb",
  "#8d71b9",
  "#d47073",
  "#69887a",
  "#4da6ae",
];
export const pages = {
  now: ["sun", "Today"],
  tasks: ["list-todo", "Tasks"],
  projects: ["folders", "Projects"],
  library: ["library-big", "Library"],
  ...(isTauri() && navigator.platform.startsWith("Mac")
    ? { activity: ["clock-3", "Activity"] }
    : {}),
  review: ["chart-no-axes-column", "Review"],
};

const styles = stylex.create({
  projects: { display: "grid", gap: 2, gridTemplateColumns: "100%" },
  project: { paddingBlock: 10, paddingInline: 15, gap: 15 },
  name: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  dot: { marginLeft: 3 },
  links: { display: "grid", gap: 4 },
  link: {
    borderRadius: 99,
    paddingBlock: 11,
    paddingInline: 13,
    width: "100%",
    justifyContent: "start",
    gap: 13,
    fontSize: 14,
    letterSpacing: "-0.01em",
    color: "var(--nav)",
    minWidth: 0,
    backgroundColor: { default: "transparent", ":hover": "var(--nav-hover)" },
  },
  selected: {
    backgroundColor: {
      default: "var(--selected)",
      ":hover": "var(--selected)",
    },
    color: "var(--green)",
    fontWeight: 580,
    boxShadow: "var(--rim), var(--lift)",
  },
  count: {
    marginLeft: "auto",
    backgroundColor: "var(--count)",
    borderRadius: 99,
    paddingBlock: 1,
    paddingInline: 6,
  },
});

function icon(h: Html.H<never>, glyph: string, size: number) {
  const length = String(size);
  return h.svg
    .attrs({ width: length, height: length, "aria-hidden": "true" })
    .children(h.use.attr("href", "/icons.svg#" + glyph));
}

const Navigation = Html.component({
  name: "Navigation",
  props: Schema.Struct({
    current: Schema.String,
    count: Schema.Number,
    scope: Schema.String,
    projects: Schema.Array(
      Schema.Struct({ name: Schema.String, paused: Schema.Number }),
    ),
  }),
  model: Schema.Struct({}),
  message: Schema.Never,
}).make({
  init: () => ({}),
  update: ($) => $.model,
  view: (h) => {
    const link = (op: "scope" | "page", id: string, selected: boolean) =>
      h.button
        .attrs({
          type: "button",
          "data-op": op,
          "data-id": id,
          "aria-current": selected ? "page" : "false",
        })
        .class(
          stylex.props(
            styles.link,
            op === "scope" && styles.project,
            selected && styles.selected,
          ).className,
        );
    return h.div(
      h.nav
        .class(stylex.props(styles.links).className)
        .attr("aria-label", "Workspace")
        .children(
          ...Object.entries(pages).map(([key, [glyph, label]]) =>
            link("page", key, h.props.current === key).children(
              icon(h, glyph, 19),
              label,
              key === "tasks"
                ? h.small
                    .class(stylex.props(styles.count).className)
                    .children(String(h.props.count))
                : "",
            ),
          ),
        ),
      h.div.class("between", "label").children(
        "Projects",
        h.button
          .class("icon")
          .attrs({
            "data-op": "project",
            "data-id": "",
            "aria-label": "New project",
            title: "New project",
          })
          .children(icon(h, "plus", 16)),
      ),
      h.nav
        .class(stylex.props(styles.projects).className)
        .attr("aria-label", "Projects")
        .children(
          ...h.props.projects.map(({ name, paused }, index) =>
            link("scope", name, h.props.scope === name).children(
              h.i
                .class(stylex.props(styles.dot).className)
                .style({ backgroundColor: colors[index % colors.length] }),
              h.span.class(stylex.props(styles.name).className).children(name),
              paused ? icon(h, "circle-pause", 15) : "",
            ),
          ),
        ),
    );
  },
});

const Toolbar = Html.component({
  name: "Toolbar",
  props: Schema.Struct({ page: Schema.String }),
  model: Schema.Struct({}),
  message: Schema.Never,
}).make({
  init: () => ({}),
  update: ($) => $.model,
  view: (h) => {
    const [glyph, label] =
      pages[h.props.page as keyof typeof pages] ?? pages.now;
    return h.header(
      h.nav
        .class("dock")
        .attr("aria-label", "Workspace")
        .children(
          ...Object.entries(pages).map(([key, [glyph, title]]) =>
            h.button
              .attrs({
                "data-op": "page",
                "data-id": key,
                "aria-current": key === h.props.page ? "page" : "false",
              })
              .children(icon(h, glyph, 19), title),
          ),
        ),
      h.div(
        h.button
          .class("icon", "mobile")
          .attrs({
            "data-op": "menu",
            "aria-label": "Open navigation",
            title: "Open navigation",
          })
          .children(icon(h, "menu", 22)),
        icon(h, glyph, 18),
        label,
      ),
      h.div(
        h.button
          .class("secondary", "quick-search")
          .attrs({
            "data-op": "search",
            "aria-label": "Search tasks",
            title: "Search tasks",
          })
          .children(
            icon(h, "search", 16),
            h.kbd(/Mac/.test(navigator.platform) ? "⌘ K" : "Ctrl K"),
          ),
        h.button
          .class("primary")
          .attr("data-op", "new")
          .children(icon(h, "plus", 17), " New task"),
      ),
    );
  },
});

Effect.runFork(
  Layer.launch(
    Layer.merge(
      BrowserHost.defineElement("gotham-navigation", Navigation, {
        shadow: false,
        props: { current: "now", count: 0, projects: [], scope: "" },
      }),
      BrowserHost.defineElement("gotham-toolbar", Toolbar, {
        shadow: false,
        props: { page: "now" },
      }),
    ),
  ),
);
