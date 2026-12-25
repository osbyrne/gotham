import * as stylex from "@stylexjs/stylex";

export const tokens = stylex.defineVars({
  surface: "#ffffff",
  ink: "#09090b",
  dim: "#52525b",
  line: "#e4e4e7",
  ctaBg: "#09090b",
  ctaInk: "#ffffff",
  ctaHover: "#27272a",
  secondaryBg: "#f4f4f5",
  secondaryHover: "#e4e4e7",
  secondaryBorder: "#d4d4d8",
});

export const darkTheme = stylex.createTheme(tokens, {
  surface: "#050506",
  ink: "#fafafa",
  dim: "#a1a1aa",
  line: "#27272a",
  ctaBg: "#fafafa",
  ctaInk: "#09090b",
  ctaHover: "#e4e4e7",
  secondaryBg: "#18181b",
  secondaryHover: "#27272a",
  secondaryBorder: "#3f3f46",
});
