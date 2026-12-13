import { defineConfig } from "vite";
import stylex from "@stylexjs/unplugin";

export default defineConfig({
  root: "web",
  plugins: [stylex.vite()],
  server: { host: "127.0.0.1", port: 1420, strictPort: true },
  build: { outDir: "../dist", emptyOutDir: true },
});
