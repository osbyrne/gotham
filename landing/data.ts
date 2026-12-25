import { Schema } from "effect";

export const ThemeMode = Schema.Literals(["light", "dark"]);
export type ThemeMode = typeof ThemeMode.Type;

export const APP_TITLE = "Gotham";
export const FALLBACK_DOWNLOAD_URL = "https://github.com/osbyrne/gotham/releases/latest";
export const LATEST_RELEASE_API = "https://api.github.com/repos/osbyrne/gotham/releases/latest";
export const NIX_APP_STORE_URL =
  "nix-app-store://install?flake=github%3Aosbyrne%2Fgotham&name=Gotham";
export const NIX_APP_STORE_SITE_URL = "https://nixappstore.osbyrne.workers.dev/";

export interface GitHubReleaseResponse {
  readonly tag_name?: string;
  readonly assets?: ReadonlyArray<{
    readonly name?: string;
    readonly browser_download_url?: string;
  }>;
}

export interface ReleaseInfo {
  readonly tagName: string | null;
  readonly downloadUrl: string;
}

export function resolveLatestRelease(data: GitHubReleaseResponse): ReleaseInfo {
  const dmgAsset = data.assets?.find((asset) => asset.name?.endsWith(".dmg"));
  return {
    tagName: data.tag_name ?? null,
    downloadUrl: dmgAsset?.browser_download_url ?? FALLBACK_DOWNLOAD_URL,
  };
}
