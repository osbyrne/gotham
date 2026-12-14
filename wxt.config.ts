import { defineConfig } from "wxt";

export default defineConfig({
  srcDir: "extension",
  imports: false,
  outDirTemplate: "../browser-dist{{modeSuffix}}",
  zip: { artifactTemplate: "{{name}}-{{version}}-{{browser}}{{modeSuffix}}.zip" },
  manifest: {
    name: "Gotham",
    description:
      "Check your next action, capture a page and optionally sample active sites.",
    version: "0.1.0",
    incognito: "not_allowed",
    permissions: ["activeTab", "storage", "alarms"],
    optional_permissions: ["tabs", "idle"],
    host_permissions: ["http://127.0.0.1/*"],
    action: {
      default_title: "Gotham",
    },
  },
});
