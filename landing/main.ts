import { Effect, Layer } from "effect";
import { BrowserHost } from "effect/ui/html";
import { LandingPage } from "./App";

if (import.meta.env.DEV) import("virtual:stylex:runtime");

const container = document.getElementById("app");
if (!container) {
  throw new Error("Missing #app mount container");
}

Effect.runFork(Layer.launch(BrowserHost.mount(LandingPage, {}, container)));
