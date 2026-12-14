import { defineConfig } from "wxt";

const icons = {
  16: "icon/16x16.png",
  32: "icon/32x32.png",
  48: "icon/48x48.png",
  128: "icon/128x128.png",
};

export default defineConfig({
  srcDir: "extension",
  publicDir: "extension/public",
  imports: false,
  watchOptions: {
    ignored: ["**/browser-dist*/**", "**/target/**", "**/dist/**"],
  },
  outDirTemplate: "../browser-dist{{modeSuffix}}",
  zip: {
    artifactTemplate: "{{name}}-{{version}}-{{browser}}{{modeSuffix}}.zip",
  },
  manifest: {
    name: "Gotham",
    description:
      "Check your next action, capture a page and optionally sample active sites.",
    version: "0.1.0",
    incognito: "not_allowed",
    permissions: ["activeTab", "storage", "alarms"],
    optional_permissions: ["tabs", "idle"],
    host_permissions: ["http://127.0.0.1/*", "http://localhost/*"],
    icons,
    action: {
      default_icon: icons,
      default_title: "Gotham",
    },
  },
});
