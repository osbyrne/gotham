import * as stylex from "@stylexjs/stylex";
import { Effect, Schema } from "effect";
import { Command, Head, UiSchema } from "effect/ui";
import { Html, HtmlHead, HtmlSubscription } from "effect/ui/html";
import {
  APP_SCREENS,
  DESKTOP_SCREENS,
  QUICKSTART_COMMANDS,
  SURFACES,
  ScreenId,
  ThemeMode,
  rankQueue,
  type AppScreen,
} from "./data";
import { styles } from "./styles";
import { darkTheme } from "./tokens.stylex";

const Model = Schema.Struct({
  theme: ThemeMode,
  themeOverridden: Schema.Boolean,
  activeScreen: ScreenId,
  lightbox: Schema.NullOr(ScreenId),
  capacity: Schema.NullOr(Schema.Number),
  activeTaskId: Schema.NullOr(Schema.String),
  deferredIds: Schema.Array(Schema.String),
  helionStalled: Schema.Boolean,
  copiedId: Schema.NullOr(Schema.String),
});

const Message = UiSchema.TaggedEnum({
  SystemDarkChanged: { dark: Schema.Boolean },
  ToggleTheme: {},
  SelectScreen: { id: ScreenId },
  OpenLightbox: { id: ScreenId },
  CloseLightbox: {},
  StepLightbox: { delta: Schema.Number },
  SetCapacity: { minutes: Schema.NullOr(Schema.Number) },
  ToggleFocus: { taskId: Schema.String },
  DeferTask: { taskId: Schema.String },
  ResetSimulator: {},
  ToggleHelionStalled: {},
  CopyRequested: { id: Schema.String, text: Schema.String },
  CopyCompleted: { id: Schema.String },
  CopyCleared: { id: Schema.String },
  CopyFailed: {},
});

type Msg = typeof Message.Type;

const CopyCommand = Command.make(
  "CopyCommand",
  { args: { id: Schema.String, text: Schema.String } },
  ({ id, text }) =>
    Effect.tryPromise(() => navigator.clipboard.writeText(text)).pipe(
      Effect.match({
        onSuccess: () => Message.CopyCompleted({ id }),
        onFailure: () => Message.CopyFailed(),
      }),
    ),
);

const ResetCopiedBadge = Command.make(
  "ResetCopiedBadge",
  { args: { id: Schema.String } },
  ({ id }) => Effect.sleep("1800 millis").pipe(Effect.as(Message.CopyCleared({ id }))),
);

function icon(h: Html.H<Msg>, glyph: string, size = 16) {
  const s = String(size);
  return h.svg
    .attrs({ width: s, height: s, "aria-hidden": "true" })
    .children(h.use.attr("href", `/icons.svg#${glyph}`));
}

function accentDotStyle(key: AppScreen["accentKey"]) {
  switch (key) {
    case "focus":
      return styles.dotFocus;
    case "work":
      return styles.dotWork;
    case "comms":
      return styles.dotComms;
    case "health":
      return styles.dotHealth;
    case "browsing":
      return styles.dotBrowsing;
    case "sleep":
      return styles.dotSleep;
  }
}

function screenSrc(screen: AppScreen, theme: ThemeMode): string {
  return theme === "dark" ? screen.darkSrc : screen.lightSrc;
}

function findScreen(id: ScreenId): AppScreen {
  return APP_SCREENS.find((s) => s.id === id) ?? APP_SCREENS[0]!;
}

function stepScreen(current: ScreenId, delta: number): ScreenId {
  const idx = APP_SCREENS.findIndex((s) => s.id === current);
  const next = (idx + delta + APP_SCREENS.length) % APP_SCREENS.length;
  return APP_SCREENS[next]!.id;
}

export const LandingPage = Html.component({
  name: "GothamLandingPage",
  model: Model,
  message: Message,
}).make({
  init: () => ({
    theme: "light" as ThemeMode,
    themeOverridden: false,
    activeScreen: "today" as ScreenId,
    lightbox: null,
    capacity: 30,
    activeTaskId: "t-essor",
    deferredIds: [],
    helionStalled: true,
    copiedId: null,
  }),

  head: () => [Head.title("Gotham · What deserves your attention next?"), HtmlHead.lang("en")],

  subscriptions: ({ model }) => [
    HtmlSubscription.onMediaQuery("(prefers-color-scheme: dark)", (dark) =>
      Message.SystemDarkChanged({ dark }),
    ),
    model.lightbox !== null &&
      HtmlSubscription.onDocument("keydown", ({ key }) => {
        if (key === "Escape") return Message.CloseLightbox();
        if (key === "ArrowRight") return Message.StepLightbox({ delta: 1 });
        if (key === "ArrowLeft") return Message.StepLightbox({ delta: -1 });
        return undefined;
      }),
  ],

  update: ($, message) =>
    Message.match(message, {
      SystemDarkChanged: ({ dark }) =>
        $.model.themeOverridden ? $.model : $.evolve({ theme: dark ? "dark" : "light" }),
      ToggleTheme: () =>
        $.evolve({
          theme: $.model.theme === "dark" ? "light" : "dark",
          themeOverridden: true,
        }),
      SelectScreen: ({ id }) => ({ ...$.model, activeScreen: id }),
      OpenLightbox: ({ id }) => ({ ...$.model, lightbox: id }),
      CloseLightbox: () => ({ ...$.model, lightbox: null }),
      StepLightbox: ({ delta }) =>
        $.model.lightbox === null
          ? $.model
          : { ...$.model, lightbox: stepScreen($.model.lightbox, delta) },
      SetCapacity: ({ minutes }) => ({ ...$.model, capacity: minutes }),
      ToggleFocus: ({ taskId }) => ({
        ...$.model,
        activeTaskId: $.model.activeTaskId === taskId ? null : taskId,
      }),
      DeferTask: ({ taskId }) => ({
        ...$.model,
        activeTaskId: $.model.activeTaskId === taskId ? null : $.model.activeTaskId,
        deferredIds: [...$.model.deferredIds, taskId],
      }),
      ResetSimulator: () => ({
        ...$.model,
        capacity: 30,
        activeTaskId: "t-essor",
        deferredIds: [],
        helionStalled: true,
      }),
      ToggleHelionStalled: () => ({
        ...$.model,
        helionStalled: !$.model.helionStalled,
      }),
      CopyRequested: ({ id, text }) => $.run(CopyCommand.make({ id, text })),
      CopyCompleted: ({ id }) => $.evolve({ copiedId: id }).run(ResetCopiedBadge.make({ id })),
      CopyCleared: ({ id }) => ($.model.copiedId === id ? { ...$.model, copiedId: null } : $.model),
      CopyFailed: () => $.model,
    }),

  view: (h, model) => {
    const active = findScreen(model.activeScreen);
    const ranked = rankQueue({
      capacity: model.capacity,
      activeId: model.activeTaskId,
      deferredIds: model.deferredIds,
      helionStalled: model.helionStalled,
    });
    const [top, ...rest] = ranked;

    const calendarScreen = findScreen("calendar");
    const projectsScreen = findScreen("projects");
    const healthScreen = findScreen("health");
    const reviewScreen = findScreen("review");
    const journalScreen = findScreen("journal");

    const desktopFrame = (screen: AppScreen, address: string) =>
      h.div.class(stylex.props(styles.windowFrame).className).children(
        h.div.class(stylex.props(styles.windowChrome).className).children(
          h.div
            .class(stylex.props(styles.trafficLights).className)
            .attr("aria-hidden", "true")
            .children(
              h.span.class(stylex.props(styles.trafficDot).className),
              h.span.class(stylex.props(styles.trafficDot).className),
              h.span.class(stylex.props(styles.trafficDot).className),
            ),
          h.span.class(stylex.props(styles.windowAddress).className).children(address),
          h.button
            .attr("type", "button")
            .class(stylex.props(styles.zoomTrigger).className)
            .on("click", Message.OpenLightbox({ id: screen.id }))
            .children(icon(h, "search", 13), "Inspect"),
        ),
        h.button
          .attr("type", "button")
          .attr("aria-label", `Inspect ${screen.label} screenshot full size`)
          .class(stylex.props(styles.screenshotButton).className)
          .on("click", Message.OpenLightbox({ id: screen.id }))
          .children(
            h.img.class(stylex.props(styles.desktopScreenshot).className).attrs({
              src: screenSrc(screen, model.theme),
              alt: screen.alt,
              width: "1280",
              height: "800",
            }),
          ),
      );

    const featureCopy = (screen: AppScreen) =>
      h.div
        .class(stylex.props(styles.featureCopy).className)
        .children(
          h.div
            .class(stylex.props(styles.sectionEyebrow).className)
            .children(
              h.span.class(stylex.props(styles.dot, accentDotStyle(screen.accentKey)).className),
              screen.eyebrow,
            ),
          h.h3.class(stylex.props(styles.featureHeading).className).children(screen.headline),
          h.p.class(stylex.props(styles.featureBody).className).children(screen.summary),
          h.ul
            .class(stylex.props(styles.bulletList).className)
            .children(
              ...screen.bullets.map((item) =>
                h.li
                  .class(stylex.props(styles.bulletItem).className)
                  .children(
                    h.span
                      .class(stylex.props(styles.bulletIcon).className)
                      .children(icon(h, "check", 15)),
                    h.span(item),
                  ),
              ),
            ),
        );

    return h.div
      .class(stylex.props(styles.page, model.theme === "dark" && darkTheme).className)
      .children(
        // Sticky Navigation Header
        h.header.class(stylex.props(styles.header).className).children(
          h.div.class(stylex.props(styles.container, styles.headerInner).className).children(
            h.a
              .attr("href", "#top")
              .class(stylex.props(styles.brand).className)
              .children(
                h.img.class(stylex.props(styles.brandIcon).className).attrs({
                  src: "/gotham.svg",
                  alt: "",
                  width: "26",
                  height: "26",
                }),
                "Gotham",
              ),
            h.nav
              .attr("aria-label", "Primary")
              .class(stylex.props(styles.nav).className)
              .children(
                h.a
                  .attr("href", "#interface")
                  .class(stylex.props(styles.navLink).className)
                  .children("Interface"),
                h.a
                  .attr("href", "#walkthrough")
                  .class(stylex.props(styles.navLink).className)
                  .children("Screenshots"),
                h.a
                  .attr("href", "#ranking")
                  .class(stylex.props(styles.navLink).className)
                  .children("How it ranks"),
                h.a
                  .attr("href", "#surfaces")
                  .class(stylex.props(styles.navLink).className)
                  .children("Surfaces"),
                h.a
                  .attr("href", "#run")
                  .class(stylex.props(styles.navLink).className)
                  .children("Run locally"),
              ),
            h.div.class(stylex.props(styles.headerActions).className).children(
              h.button
                .attr("type", "button")
                .attr(
                  "aria-label",
                  model.theme === "dark"
                    ? "Switch to light appearance"
                    : "Switch to dark appearance",
                )
                .class(stylex.props(styles.iconButton).className)
                .on("click", Message.ToggleTheme())
                .children(
                  icon(h, model.theme === "dark" ? "sun" : "moon", 15),
                  model.theme === "dark" ? "Light" : "Dark",
                ),
              h.a
                .attr("href", "#run")
                .class(stylex.props(styles.primaryButton, styles.primaryButtonCompact).className)
                .children("Run locally", icon(h, "arrow-right", 14)),
            ),
          ),
        ),

        // Main Content
        h.main.attr("id", "top").children(
          // Hero + Interactive Live Screenshot Showcase
          h.section.class(stylex.props(styles.hero).className).children(
            h.div.class(stylex.props(styles.container).className).children(
              h.div.class(stylex.props(styles.heroHeader).className).children(
                h.div.class(stylex.props(styles.eyebrowPill).className).children(
                  h.span
                    .class(stylex.props(styles.dotCluster).className)
                    .attr("aria-hidden", "true")
                    .children(
                      h.span.class(stylex.props(styles.dot, styles.dotFocus).className),
                      h.span.class(stylex.props(styles.dot, styles.dotWork).className),
                      h.span.class(stylex.props(styles.dot, styles.dotComms).className),
                      h.span.class(stylex.props(styles.dot, styles.dotHealth).className),
                    ),
                  "Local-first · macOS · Web · Chrome · Android · Offline PWA",
                ),
                h.h1
                  .class(stylex.props(styles.heroTitle).className)
                  .children("What deserves your attention next?"),
                h.p
                  .class(stylex.props(styles.heroSubtitle).className)
                  .children(
                    "Gotham keeps several projects moving in parallel. It chooses one next decision or action, explains the tradeoff, maps your real 24-hour timeline, and verifies weekly outcomes in local SQLite.",
                  ),
                h.div.class(stylex.props(styles.heroCtas).className).children(
                  h.a
                    .attr("href", "#run")
                    .class(stylex.props(styles.primaryButton).className)
                    .children(icon(h, "play", 15), "Run Gotham locally"),
                  h.a
                    .attr("href", "#ranking")
                    .class(stylex.props(styles.secondaryButton).className)
                    .children("Try the ranking queue"),
                ),
              ),

              // Hero Interactive Screenshot Window
              h.div
                .attr("id", "interface")
                .class(stylex.props(styles.showcaseWrap).className)
                .children(
                  h.div.class(stylex.props(styles.showcaseControls).className).children(
                    h.div
                      .attr("role", "tablist")
                      .attr("aria-label", "Gotham application views")
                      .class(stylex.props(styles.tabBar).className)
                      .children(
                        ...DESKTOP_SCREENS.map((screen) => {
                          const selected = screen.id === model.activeScreen;
                          return h.button
                            .attrs({
                              type: "button",
                              role: "tab",
                              "aria-selected": selected ? "true" : "false",
                            })
                            .class(
                              stylex.props(styles.tabButton, selected && styles.tabButtonActive)
                                .className,
                            )
                            .on("click", Message.SelectScreen({ id: screen.id }))
                            .children(icon(h, screen.glyph, 15), screen.label);
                        }),
                      ),
                    h.button
                      .attr("type", "button")
                      .class(stylex.props(styles.iconButton).className)
                      .on("click", Message.ToggleTheme())
                      .children(
                        icon(h, model.theme === "dark" ? "sun" : "moon", 14),
                        model.theme === "dark" ? "Viewing dark UI" : "Viewing light UI",
                      ),
                  ),
                  h.div.class(stylex.props(styles.windowFrame).className).children(
                    h.div.class(stylex.props(styles.windowChrome).className).children(
                      h.div
                        .class(stylex.props(styles.trafficLights).className)
                        .attr("aria-hidden", "true")
                        .children(
                          h.span.class(stylex.props(styles.trafficDot).className),
                          h.span.class(stylex.props(styles.trafficDot).className),
                          h.span.class(stylex.props(styles.trafficDot).className),
                        ),
                      h.span
                        .class(stylex.props(styles.windowAddress).className)
                        .children(`http://127.0.0.1:4781 · ${active.label}`),
                      h.button
                        .attr("type", "button")
                        .class(stylex.props(styles.zoomTrigger).className)
                        .on("click", Message.OpenLightbox({ id: active.id }))
                        .children(icon(h, "search", 13), "Full size"),
                    ),
                    h.button
                      .attr("type", "button")
                      .attr("aria-label", `Open ${active.label} screenshot in lightbox`)
                      .class(stylex.props(styles.screenshotButton).className)
                      .on("click", Message.OpenLightbox({ id: active.id }))
                      .children(
                        h.img.class(stylex.props(styles.desktopScreenshot).className).attrs({
                          src: screenSrc(active, model.theme),
                          alt: active.alt,
                          width: "1280",
                          height: "800",
                        }),
                      ),
                    h.div
                      .class(stylex.props(styles.showcaseCaptionBar).className)
                      .children(
                        h.div(
                          h.span
                            .class(stylex.props(styles.showcaseCaptionTitle).className)
                            .children(active.label),
                          h.span
                            .class(stylex.props(styles.showcaseCaptionSub).className)
                            .children(active.headline),
                        ),
                        h.span
                          .class(stylex.props(styles.galleryTag).className)
                          .children("Click screenshot to inspect"),
                      ),
                  ),
                ),
            ),
          ),

          // Deep-Dive Screenshot Walkthrough
          h.section
            .attr("id", "walkthrough")
            .class(stylex.props(styles.section, styles.sectionSubtle).className)
            .children(
              h.div.class(stylex.props(styles.container).className).children(
                h.div
                  .class(stylex.props(styles.sectionHeader).className)
                  .children(
                    h.div
                      .class(stylex.props(styles.sectionEyebrow).className)
                      .children("App walkthrough"),
                    h.h2
                      .class(stylex.props(styles.sectionTitle).className)
                      .children("Every screen answers one concrete question."),
                    h.p
                      .class(stylex.props(styles.sectionLead).className)
                      .children(
                        "Captured directly from Gotham's live desktop web interface and offline Journal PWA in both light and dark modes.",
                      ),
                  ),

                h.div.class(stylex.props(styles.walkthroughStack).className).children(
                  // Row 1: Calendar
                  h.div
                    .class(stylex.props(styles.featureRow).className)
                    .children(
                      featureCopy(calendarScreen),
                      desktopFrame(calendarScreen, "http://127.0.0.1:4781 · Calendar"),
                    ),

                  // Row 2: Projects (reversed)
                  h.div
                    .class(stylex.props(styles.featureRow, styles.featureRowReversed).className)
                    .children(
                      desktopFrame(projectsScreen, "http://127.0.0.1:4781 · Projects"),
                      featureCopy(projectsScreen),
                    ),

                  // Row 3: Health + Mobile Journal PWA paired
                  h.div.class(stylex.props(styles.featureRow).className).children(
                    featureCopy(healthScreen),
                    h.div.class(stylex.props(styles.pairedMedia).className).children(
                      desktopFrame(healthScreen, "http://127.0.0.1:4781 · Health"),
                      h.div.class(stylex.props(styles.phoneFrame).className).children(
                        h.div
                          .class(stylex.props(styles.phoneNotch).className)
                          .attr("aria-hidden", "true")
                          .children(h.span.class(stylex.props(styles.phonePill).className)),
                        h.button
                          .attr("type", "button")
                          .attr("aria-label", "Inspect offline Journal PWA mobile screenshot")
                          .class(stylex.props(styles.screenshotButton).className)
                          .on(
                            "click",
                            Message.OpenLightbox({
                              id: journalScreen.id,
                            }),
                          )
                          .children(
                            h.img.class(stylex.props(styles.phoneScreenshot).className).attrs({
                              src: screenSrc(journalScreen, model.theme),
                              alt: journalScreen.alt,
                              width: "390",
                              height: "844",
                              loading: "lazy",
                            }),
                          ),
                      ),
                    ),
                  ),

                  // Row 4: Review (reversed)
                  h.div
                    .class(stylex.props(styles.featureRow, styles.featureRowReversed).className)
                    .children(
                      desktopFrame(reviewScreen, "http://127.0.0.1:4781 · Review"),
                      featureCopy(reviewScreen),
                    ),
                ),

                // Complete 6-screen quick-inspect gallery
                h.div.class(stylex.props(styles.galleryGrid).className).children(
                  ...APP_SCREENS.map((screen) =>
                    h.article.class(stylex.props(styles.galleryCard).className).children(
                      h.button
                        .attr("type", "button")
                        .attr("aria-label", `Open ${screen.label} screenshot`)
                        .class(stylex.props(styles.screenshotButton).className)
                        .on("click", Message.OpenLightbox({ id: screen.id }))
                        .children(
                          h.div.class(stylex.props(styles.galleryThumbWrap).className).children(
                            h.img
                              .class(
                                stylex.props(
                                  screen.device === "mobile"
                                    ? styles.galleryThumbMobile
                                    : styles.galleryThumbDesktop,
                                ).className,
                              )
                              .attrs({
                                src: screenSrc(screen, model.theme),
                                alt: screen.alt,
                                loading: "lazy",
                              }),
                          ),
                          h.div
                            .class(stylex.props(styles.galleryMeta).className)
                            .children(
                              h.div(
                                h.div
                                  .class(stylex.props(styles.galleryTitle).className)
                                  .children(screen.label),
                                h.div
                                  .class(stylex.props(styles.galleryTag).className)
                                  .children(screen.eyebrow),
                              ),
                              icon(h, "chevron-right", 16),
                            ),
                        ),
                    ),
                  ),
                ),
              ),
            ),

          // Interactive Queue Ranking Simulator (Effect UI state)
          h.section
            .attr("id", "ranking")
            .class(stylex.props(styles.section).className)
            .children(
              h.div.class(stylex.props(styles.container).className).children(
                h.div
                  .class(stylex.props(styles.sectionHeader).className)
                  .children(
                    h.div
                      .class(stylex.props(styles.sectionEyebrow).className)
                      .children("Live queue rules"),
                    h.h2
                      .class(stylex.props(styles.sectionTitle).className)
                      .children("See how Gotham picks what comes next."),
                    h.p
                      .class(stylex.props(styles.sectionLead).className)
                      .children(
                        "No opaque prompts or shifting heuristics. Change your available time, pause the active focus, defer an item, or toggle a stalled project to see the exact deterministic order.",
                      ),
                  ),

                h.div.class(stylex.props(styles.simGrid).className).children(
                  // Left: Live Recommendation + Queue
                  h.div.class(stylex.props(styles.panel).className).children(
                    top
                      ? h.div(
                          h.div
                            .class(stylex.props(styles.simTopMeta).className)
                            .children(
                              h.span(
                                top.active
                                  ? "In focus"
                                  : top.task.decision
                                    ? "Decision needed"
                                    : "Up next",
                              ),
                              h.span(
                                model.capacity === null
                                  ? "Flexible window"
                                  : `${model.capacity} min available`,
                              ),
                            ),
                          h.h3
                            .class(stylex.props(styles.simTaskTitle).className)
                            .children(top.task.title),
                          h.div
                            .class(stylex.props(styles.metaRow).className)
                            .children(
                              h.span
                                .class(stylex.props(styles.badge).className)
                                .children(top.task.project),
                              h.span(icon(h, "clock-3", 14), ` ${top.task.minutes} min`),
                              top.task.dueToday
                                ? h.span
                                    .class(stylex.props(styles.urgentBadge).className)
                                    .children("Due today")
                                : "",
                              top.task.stalledProject ? h.span("Stalled project boost") : "",
                            ),
                          h.div
                            .class(stylex.props(styles.reasonBox).className)
                            .children(h.strong("Why this task: "), top.reason),
                          h.div.class(stylex.props(styles.simActionRow).className).children(
                            h.button
                              .attr("type", "button")
                              .class(
                                stylex.props(styles.primaryButton, styles.primaryButtonCompact)
                                  .className,
                              )
                              .on(
                                "click",
                                Message.ToggleFocus({
                                  taskId: top.task.id,
                                }),
                              )
                              .children(
                                icon(h, top.active ? "pause" : "play", 14),
                                top.active ? "Pause focus" : "Start focus",
                              ),
                            h.button
                              .attr("type", "button")
                              .class(stylex.props(styles.iconButton).className)
                              .on(
                                "click",
                                Message.DeferTask({
                                  taskId: top.task.id,
                                }),
                              )
                              .children(icon(h, "calendar-clock", 14), "Tomorrow"),
                          ),
                        )
                      : h.div(
                          h.h3
                            .class(stylex.props(styles.simTaskTitle).className)
                            .children("All sample tasks deferred."),
                          h.div.class(stylex.props(styles.simActionRow).className).children(
                            h.button
                              .attr("type", "button")
                              .class(
                                stylex.props(styles.primaryButton, styles.primaryButtonCompact)
                                  .className,
                              )
                              .on("click", Message.ResetSimulator())
                              .children(icon(h, "refresh-cw", 14), "Reset queue"),
                          ),
                        ),

                    rest.length > 0
                      ? h.div.class(stylex.props(styles.queueList).className).children(
                          h.div
                            .class(stylex.props(styles.simTopMeta).className)
                            .children("Next in queue"),
                          ...rest.map((item) =>
                            h.div.class(stylex.props(styles.queueRow).className).children(
                              h.div(
                                h.div
                                  .class(stylex.props(styles.queueRowTitle).className)
                                  .children(item.task.title),
                                h.div
                                  .class(stylex.props(styles.queueRowMeta).className)
                                  .children(
                                    `${item.task.project} · ${item.task.minutes} min${item.task.decision ? " · Decision" : ""}${item.task.stalledProject ? " · Stalled" : ""}`,
                                  ),
                              ),
                              h.button
                                .attr("type", "button")
                                .class(stylex.props(styles.copyButton).className)
                                .on(
                                  "click",
                                  Message.ToggleFocus({
                                    taskId: item.task.id,
                                  }),
                                )
                                .children(icon(h, "play", 13), "Focus"),
                            ),
                          ),
                        )
                      : "",
                  ),

                  // Right: Controls & Ranking Rules
                  h.div.class(stylex.props(styles.panel).className).children(
                    h.h3
                      .class(stylex.props(styles.surfaceName).className)
                      .children("Available time"),
                    h.div.class(stylex.props(styles.chipRow).className).children(
                      ...([15, 30, 60, null] as const).map((minutes) => {
                        const chosen = model.capacity === minutes;
                        return h.button
                          .attr("type", "button")
                          .attr("aria-pressed", chosen ? "true" : "false")
                          .class(stylex.props(styles.chip, chosen && styles.chipSelected).className)
                          .on("click", Message.SetCapacity({ minutes }))
                          .children(minutes === null ? "Flexible" : `${minutes} min`);
                      }),
                    ),

                    h.div.class(stylex.props(styles.chipRow).className).children(
                      h.button
                        .attr("type", "button")
                        .attr("aria-pressed", model.helionStalled ? "true" : "false")
                        .class(
                          stylex.props(styles.chip, model.helionStalled && styles.chipSelected)
                            .className,
                        )
                        .on("click", Message.ToggleHelionStalled())
                        .children(
                          model.helionStalled
                            ? "Helion: Stalled (boosted)"
                            : "Helion: Moving normally",
                        ),
                      model.deferredIds.length > 0
                        ? h.button
                            .attr("type", "button")
                            .class(stylex.props(styles.chip).className)
                            .on("click", Message.ResetSimulator())
                            .children(
                              icon(h, "refresh-cw", 13),
                              `Restore (${model.deferredIds.length})`,
                            )
                        : "",
                    ),

                    h.div
                      .class(stylex.props(styles.ruleOrderList).className)
                      .children(
                        h.strong("Explicit priority order"),
                        h.span("1. Active focus stays pinned at the top"),
                        h.span("2. Due today and priority commitments"),
                        h.span("3. Tasks that fit your available time"),
                        h.span("4. Personal inputs before starter suggestions"),
                        h.span("5. Stalled projects and least-recently completed"),
                      ),
                  ),
                ),
              ),
            ),

          // Multi-surface Local-First Architecture
          h.section
            .attr("id", "surfaces")
            .class(stylex.props(styles.section, styles.sectionSubtle).className)
            .children(
              h.div
                .class(stylex.props(styles.container).className)
                .children(
                  h.div
                    .class(stylex.props(styles.sectionHeader).className)
                    .children(
                      h.div
                        .class(stylex.props(styles.sectionEyebrow).className)
                        .children("Surfaces & local privacy"),
                      h.h2
                        .class(stylex.props(styles.sectionTitle).className)
                        .children("One local SQLite core. Every surface stays under your roof."),
                      h.p
                        .class(stylex.props(styles.sectionLead).className)
                        .children(
                          "Gotham binds strictly to 127.0.0.1 for web access, uses Touch ID Passkeys for the Chrome extension, and opens an authenticated LAN endpoint only for your phone.",
                        ),
                    ),
                  h.div
                    .class(stylex.props(styles.surfacesGrid).className)
                    .children(
                      ...SURFACES.map((surface) =>
                        h.article
                          .class(stylex.props(styles.surfaceCard).className)
                          .children(
                            h.div
                              .class(stylex.props(styles.surfaceCardHead).className)
                              .children(
                                h.span
                                  .class(stylex.props(styles.surfaceIconBox).className)
                                  .children(icon(h, surface.glyph, 18)),
                                h.span
                                  .class(stylex.props(styles.surfaceStack).className)
                                  .children(surface.stack),
                              ),
                            h.h3
                              .class(stylex.props(styles.surfaceName).className)
                              .children(surface.name),
                            h.p
                              .class(stylex.props(styles.surfaceDesc).className)
                              .children(surface.description),
                            h.div
                              .class(stylex.props(styles.surfaceDetail).className)
                              .children(surface.detail),
                          ),
                      ),
                    ),
                ),
            ),

          // Run Locally Quickstart
          h.section
            .attr("id", "run")
            .class(stylex.props(styles.section).className)
            .children(
              h.div.class(stylex.props(styles.container).className).children(
                h.div
                  .class(stylex.props(styles.sectionHeader).className)
                  .children(
                    h.div
                      .class(stylex.props(styles.sectionEyebrow).className)
                      .children("Quickstart"),
                    h.h2
                      .class(stylex.props(styles.sectionTitle).className)
                      .children("Run Gotham from the repository in seconds."),
                    h.p
                      .class(stylex.props(styles.sectionLead).className)
                      .children(
                        "Set GOTHAM_DATA=$(mktemp -d) for an isolated trial workspace, or point straight at ~/.gotham/gotham.sqlite.",
                      ),
                  ),
                h.div.class(stylex.props(styles.commandsGrid).className).children(
                  ...QUICKSTART_COMMANDS.map((snippet) => {
                    const copied = model.copiedId === snippet.id;
                    return h.div.class(stylex.props(styles.commandCard).className).children(
                      h.div(
                        h.div
                          .class(stylex.props(styles.surfaceName).className)
                          .children(snippet.label),
                        h.div
                          .class(stylex.props(styles.queueRowMeta).className)
                          .children(snippet.note),
                      ),
                      h.div.class(stylex.props(styles.commandBar).className).children(
                        h.code
                          .class(stylex.props(styles.commandText).className)
                          .children(snippet.command),
                        h.button
                          .attr("type", "button")
                          .class(stylex.props(styles.copyButton).className)
                          .on(
                            "click",
                            Message.CopyRequested({
                              id: snippet.id,
                              text: snippet.command,
                            }),
                          )
                          .children(
                            icon(h, copied ? "check" : "copy", 13),
                            copied ? "Copied" : "Copy",
                          ),
                      ),
                    );
                  }),
                ),
              ),
            ),
        ),

        // Footer
        h.footer.class(stylex.props(styles.footer).className).children(
          h.div.class(stylex.props(styles.container, styles.footerInner).className).children(
            h.div.class(stylex.props(styles.brand).className).children(
              h.img.class(stylex.props(styles.brandIcon).className).attrs({
                src: "/gotham.svg",
                alt: "",
                width: "22",
                height: "22",
              }),
              h.span("Gotham · Local-first personal chief of staff"),
            ),
            h.div
              .class(stylex.props(styles.techPills).className)
              .children(
                h.span.class(stylex.props(styles.badge).className).children("Bun"),
                h.span.class(stylex.props(styles.badge).className).children("EffectTS"),
                h.span.class(stylex.props(styles.badge).className).children("Effect UI"),
                h.span.class(stylex.props(styles.badge).className).children("StyleX"),
              ),
          ),
        ),

        // Lightbox Modal for inspecting full-size app screenshots
        model.lightbox !== null
          ? (() => {
              const current = findScreen(model.lightbox);
              return h.div
                .attrs({
                  role: "dialog",
                  "aria-modal": "true",
                  "aria-label": `${current.label} screenshot preview`,
                })
                .class(stylex.props(styles.lightboxBackdrop).className)
                .on("click", Message.CloseLightbox())
                .children(
                  h.div
                    .class(stylex.props(styles.lightboxDialog).className)
                    .on("click", () => undefined)
                    .children(
                      h.div.class(stylex.props(styles.lightboxHeader).className).children(
                        h.div(
                          h.span
                            .class(stylex.props(styles.showcaseCaptionTitle).className)
                            .children(current.label),
                          h.span
                            .class(stylex.props(styles.showcaseCaptionSub).className)
                            .children(current.eyebrow),
                        ),
                        h.div.class(stylex.props(styles.headerActions).className).children(
                          h.button
                            .attr("type", "button")
                            .class(stylex.props(styles.iconButton).className)
                            .on("click", Message.ToggleTheme())
                            .children(
                              icon(h, model.theme === "dark" ? "sun" : "moon", 14),
                              model.theme === "dark" ? "Light" : "Dark",
                            ),
                          h.button
                            .attr("type", "button")
                            .attr("aria-label", "Previous screenshot")
                            .class(stylex.props(styles.iconButton).className)
                            .on("click", Message.StepLightbox({ delta: -1 }))
                            .children(icon(h, "chevron-left", 15)),
                          h.button
                            .attr("type", "button")
                            .attr("aria-label", "Next screenshot")
                            .class(stylex.props(styles.iconButton).className)
                            .on("click", Message.StepLightbox({ delta: 1 }))
                            .children(icon(h, "chevron-right", 15)),
                          h.button
                            .attr("type", "button")
                            .attr("aria-label", "Close preview")
                            .class(stylex.props(styles.iconButton).className)
                            .on("click", Message.CloseLightbox())
                            .children(icon(h, "x", 15), "Close"),
                        ),
                      ),
                      h.div.class(stylex.props(styles.lightboxBody).className).children(
                        h.img
                          .class(
                            stylex.props(
                              current.device === "mobile"
                                ? styles.lightboxImgMobile
                                : styles.lightboxImgDesktop,
                            ).className,
                          )
                          .attrs({
                            src: screenSrc(current, model.theme),
                            alt: current.alt,
                          }),
                      ),
                      h.div
                        .class(stylex.props(styles.lightboxFooter).className)
                        .children(
                          h.span(current.headline),
                          h.span("Use ← / → to browse · Esc to close"),
                        ),
                    ),
                );
            })()
          : "",
      );
  },
});
