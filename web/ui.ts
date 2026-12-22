import type { Html } from "effect/ui/html";
import { styles } from "./styles";
import type { EntityKind } from "./types";

export function icon<M>(h: Html.H<M>, glyph: string, size = 16) {
  const s = String(size);
  return h.svg
    .attrs({ width: s, height: s, "aria-hidden": "true" })
    .children(h.use.attr("href", `/icons.svg#${glyph}`));
}

export function entityKindGlyph(kind: EntityKind): string {
  switch (kind) {
    case "person":
      return "user";
    case "organization":
      return "building";
    case "project":
      return "folder";
    case "tool":
      return "wrench";
    case "topic":
      return "tag";
    default:
      return "network";
  }
}

export function entityKindPillStyle(kind: EntityKind) {
  switch (kind) {
    case "person":
      return styles.pillBlue;
    case "project":
      return styles.pillPurple;
    case "organization":
      return styles.pillAmber;
    case "tool":
      return styles.pillGreen;
    default:
      return false as const;
  }
}

export function statusPillStyle(status: string) {
  switch (status) {
    case "connected":
    case "executed":
    case "done":
      return styles.pillGreen;
    case "proposed":
    case "pending":
    case "open":
      return styles.pillAmber;
    case "rejected":
    case "failed":
    case "error":
    case "cancelled":
    case "expired":
      return styles.pillRed;
    case "undone":
      return styles.pillBlue;
    default:
      return false as const;
  }
}
