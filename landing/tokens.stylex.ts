import * as stylex from "@stylexjs/stylex";

export const tokens = stylex.defineVars({
  surface: "#ffffff",
  ink: "#09090b",
  inkSoft: "#27272a",
  dim: "#52525b",
  faint: "#71717a",
  line: "#e4e4e7",
  ctaBg: "#09090b",
  ctaInk: "#ffffff",
  ctaHover: "#27272a",
});

export const darkTheme = stylex.createTheme(tokens, {
  surface: "#050506",
  ink: "#fafafa",
  inkSoft: "#d4d4d8",
  dim: "#a1a1aa",
  faint: "#71717a",
  line: "#27272a",
  ctaBg: "#fafafa",
  ctaInk: "#09090b",
  ctaHover: "#e4e4e7",
});
