import * as stylex from "@stylexjs/stylex";
import { Schema } from "effect";
import { Head, UiSchema } from "effect/ui";
import { Html, HtmlHead, HtmlSubscription } from "effect/ui/html";
import { STORY, ThemeMode } from "./data";
import { styles } from "./styles";
import { darkTheme } from "./tokens.stylex";

const Model = Schema.Struct({
  theme: ThemeMode,
  downloadClicked: Schema.Boolean,
});

const Message = UiSchema.TaggedEnum({
  SystemDarkChanged: { dark: Schema.Boolean },
  DownloadClicked: {},
});

export const LandingPage = Html.component({
  name: "GothamLandingPage",
  model: Model,
  message: Message,
}).make({
  init: () => ({
    theme: "light" as ThemeMode,
    downloadClicked: false,
  }),

  head: () => [Head.title("Gotham"), HtmlHead.lang("en")],

  subscriptions: () => [
    HtmlSubscription.onMediaQuery("(prefers-color-scheme: dark)", (dark) =>
      Message.SystemDarkChanged({ dark }),
    ),
  ],

  update: ($, message) =>
    Message.match(message, {
      SystemDarkChanged: ({ dark }) => $.evolve({ theme: dark ? "dark" : "light" }),
      DownloadClicked: () => $.evolve({ downloadClicked: true }),
    }),

  view: (h, model) =>
    h.div.class(stylex.props(styles.page, model.theme === "dark" && darkTheme).className).children(
      h.main.class(stylex.props(styles.main).className).children(
        h.article.children(
          h.header
            .class(stylex.props(styles.opening).className)
            .children(
              h.h1.class(stylex.props(styles.title).className).children(STORY.title),
              h.p.class(stylex.props(styles.lead).className).children(STORY.lead),
            ),
          ...STORY.chapters.map((chapter) =>
            h.section
              .attr("id", chapter.id)
              .class(stylex.props(styles.chapter).className)
              .children(
                h.span.class(stylex.props(styles.numeral).className).children(chapter.numeral),
                h.h2.class(stylex.props(styles.heading).className).children(chapter.heading),
                ...chapter.paragraphs.map((paragraph) =>
                  h.p.class(stylex.props(styles.paragraph).className).children(paragraph),
                ),
                chapter.pullQuote
                  ? h.blockquote
                      .class(stylex.props(styles.pullQuote).className)
                      .children(chapter.pullQuote)
                  : null,
              ),
          ),
          h.hr.class(stylex.props(styles.divider).className),
          h.section
            .attr("id", "download")
            .class(stylex.props(styles.ending).className)
            .children(
              h.h2.class(stylex.props(styles.heading).className).children(STORY.ending.heading),
              h.p.class(stylex.props(styles.endingCopy).className).children(STORY.ending.copy),
              h.button
                .attr("type", "button")
                .class(stylex.props(styles.downloadButton).className)
                .on("click", Message.DownloadClicked())
                .children(STORY.ending.downloadLabel),
              model.downloadClicked
                ? h.p
                    .attrs({ role: "status", "aria-live": "polite" })
                    .class(stylex.props(styles.downloadNotice).className)
                    .children(STORY.ending.downloadNotice)
                : null,
            ),
        ),
      ),
    ),
});
