import * as stylex from "@stylexjs/stylex";
import { Effect, Queue, Schema, Stream } from "effect";
import { Command, Head, Mount, UiSchema } from "effect/ui";
import { Html, HtmlHead, HtmlSubscription } from "effect/ui/html";
import {
  APP_TITLE,
  FALLBACK_DOWNLOAD_URL,
  LATEST_RELEASE_API,
  NIX_APP_STORE_SITE_URL,
  NIX_APP_STORE_URL,
  ThemeMode,
  resolveLatestRelease,
  type GitHubReleaseResponse,
} from "./data";
import { styles } from "./styles";
import { darkTheme } from "./tokens.stylex";

const Model = Schema.Struct({
  theme: ThemeMode,
  tagName: Schema.NullOr(Schema.String),
  downloadUrl: Schema.String,
  eye3dReady: Schema.Boolean,
});

const Message = UiSchema.TaggedEnum({
  SystemDarkChanged: { dark: Schema.Boolean },
  ReleaseLoaded: {
    tagName: Schema.NullOr(Schema.String),
    downloadUrl: Schema.String,
  },
  ReleaseLoadFailed: {},
  Eye3DReady: { ready: Schema.Boolean },
});

function supportsInteractiveEye3D(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return false;
  }
  const hasFinePointer = window.matchMedia("(hover: hover) and (pointer: fine)").matches;
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  return hasFinePointer && !reducedMotion;
}

const AttachEye3D = Mount.makeStream("AttachEye3D", {}, (canvas: HTMLCanvasElement) =>
  Stream.callback<boolean>((queue) =>
    Effect.acquireRelease(
      Effect.sync(() => {
        if (!supportsInteractiveEye3D()) {
          return () => {};
        }

        let cancelled = false;
        let disposeEye: (() => void) | null = null;

        void import("./eye3d")
          .then(({ mountEye3D }) => {
            if (cancelled) return;
            disposeEye = mountEye3D(canvas, {
              onReady: () => {
                Queue.offerUnsafe(queue, true);
              },
              onError: () => {
                Queue.offerUnsafe(queue, false);
              },
            });
          })
          .catch(() => {
            if (!cancelled) Queue.offerUnsafe(queue, false);
          });

        return () => {
          cancelled = true;
          disposeEye?.();
        };
      }),
      (dispose) => Effect.sync(dispose),
    ),
  ),
);

const FetchLatestReleaseCmd = Command.make("FetchLatestRelease", {}, () =>
  Effect.tryPromise({
    try: async () => {
      const res = await fetch(LATEST_RELEASE_API, {
        headers: { Accept: "application/vnd.github+json" },
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data = (await res.json()) as GitHubReleaseResponse;
      return resolveLatestRelease(data);
    },
    catch: (error) => new Error(`Release lookup failed: ${String(error)}`),
  }).pipe(
    Effect.match({
      onSuccess: (info) =>
        Message.ReleaseLoaded({
          tagName: info.tagName,
          downloadUrl: info.downloadUrl,
        }),
      onFailure: () => Message.ReleaseLoadFailed(),
    }),
  ),
);

function appleLogo<M>(h: Html.H<M>) {
  return h.svg
    .class(stylex.props(styles.appleIcon).className)
    .attrs({
      viewBox: "0 0 24 24",
      fill: "currentColor",
      "aria-hidden": "true",
    })
    .children(
      h.path.attr(
        "d",
        "M18.71 19.5c-.83 1.24-1.71 2.45-3.05 2.47-1.34.03-1.77-.79-3.29-.79-1.53 0-2 .77-3.27.82-1.31.05-2.3-1.32-3.14-2.53C4.25 17 2.94 12.45 4.7 9.39c.87-1.52 2.43-2.48 4.12-2.51 1.28-.02 2.5.87 3.29.87.78 0 2.26-1.07 3.81-.91.65.03 2.47.26 3.64 1.98-.09.06-2.17 1.28-2.15 3.81.03 3.02 2.65 4.03 2.68 4.04-.03.07-.42 1.44-1.38 2.83M15.97 6.33c.64-.78 1.08-1.86.96-2.94-.93.04-2.06.62-2.72 1.4-.59.68-1.11 1.78-.97 2.84 1.04.08 2.09-.52 2.73-1.3",
      ),
    );
}

export const LandingPage = Html.component({
  name: "GothamLandingPage",
  model: Model,
  message: Message,
}).make({
  init: ($) =>
    $.set({
      theme: "light" as ThemeMode,
      tagName: null,
      downloadUrl: FALLBACK_DOWNLOAD_URL,
      eye3dReady: false,
    }).run(FetchLatestReleaseCmd.make({})),

  head: () => [Head.title(APP_TITLE), HtmlHead.lang("en")],

  subscriptions: () => [
    HtmlSubscription.onMediaQuery("(prefers-color-scheme: dark)", (dark) =>
      Message.SystemDarkChanged({ dark }),
    ),
  ],

  update: ($, message) =>
    Message.match(message, {
      SystemDarkChanged: ({ dark }) => $.evolve({ theme: dark ? "dark" : "light" }),
      ReleaseLoaded: ({ tagName, downloadUrl }) => $.evolve({ tagName, downloadUrl }),
      ReleaseLoadFailed: () => $,
      Eye3DReady: ({ ready }) => $.evolve({ eye3dReady: ready }),
    }),

  view: (h, model) =>
    h.div.class(stylex.props(styles.page, model.theme === "dark" && darkTheme).className).children(
      h.main.class(stylex.props(styles.main).className).children(
        h.h1.class(stylex.props(styles.title).className).children(APP_TITLE),
        h.div.class(stylex.props(styles.eyeStage).className).children(
          h.img
            .attrs({
              src: "/gotham/gotham.png",
              alt: APP_TITLE,
              width: "144",
              height: "144",
            })
            .class(stylex.props(styles.eye, model.eye3dReady && styles.eyeHidden).className),
          h.canvas
            .attrs({
              width: "144",
              height: "144",
              "aria-hidden": "true",
            })
            .class(
              stylex.props(styles.eyeCanvas, model.eye3dReady && styles.eyeCanvasReady).className,
            )
            .onMount(AttachEye3D().pipe(Mount.map((ready) => Message.Eye3DReady({ ready })))),
        ),
        h.div.class(stylex.props(styles.ctaRow).className).children(
          h.a
            .attr("href", model.downloadUrl)
            .class(stylex.props(styles.downloadButton).className)
            .children(
              appleLogo(h),
              model.tagName
                ? `Download ${APP_TITLE} ${model.tagName} (.dmg)`
                : "Download Latest (.dmg)",
            ),
          h.div.class(stylex.props(styles.nixGroup).className).children(
            h.a
              .attr("href", NIX_APP_STORE_URL)
              .class(stylex.props(styles.nixButton).className)
              .children(
                h.img
                  .attrs({
                    src: "/gotham/nix-app-store-icon.png",
                    alt: "",
                    width: "22",
                    height: "22",
                  })
                  .class(stylex.props(styles.nixIcon).className),
                "Download with Nix App Store",
              ),
            h.a
              .attrs({
                href: NIX_APP_STORE_SITE_URL,
                target: "_blank",
                rel: "noopener noreferrer",
              })
              .class(stylex.props(styles.nixSubtext).className)
              .children("Curious about the Nix App Store?"),
          ),
        ),
      ),
    ),
});
