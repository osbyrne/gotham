import { defineConfig } from "vite";
import stylex from "@stylexjs/unplugin";
export default defineConfig({
  root: "pwa",
  plugins: [stylex.vite()],
  build: {
    outDir: "../.output/journal",
    emptyOutDir: true,
    cssCodeSplit: false,
    rolldownOptions: {
      output: { entryFileNames: "app.js", assetFileNames: "[name][extname]" },
    },
  },
});
