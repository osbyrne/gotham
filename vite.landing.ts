import { defineConfig } from "vite";
import stylex from "@stylexjs/unplugin";

export default defineConfig({
  base: "/gotham/",
  root: "landing",
  cacheDir: "../node_modules/.vite-gotham-landing",
  plugins: [stylex.vite()],
  server: { host: "127.0.0.1", port: 4179, strictPort: true },
  build: {
    outDir: "../.output/landing/gotham",
    emptyOutDir: true,
    cssCodeSplit: false,
    chunkSizeWarningLimit: 700,
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            {
              name: "three",
              test: /node_modules\/three/,
            },
          ],
        },
      },
    },
  },
});
