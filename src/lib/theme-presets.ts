import type { ThemeConfig } from "@/types/database";

/** Storefront color presets for the "Vector Corporate" design system. */
export const THEME_PRESETS: Array<{ id: ThemeConfig["preset"]; label: string; config: ThemeConfig }> = [
  {
    id: "neo-cyan",
    label: "Corporate Blue (Default)",
    config: {
      preset: "neo-cyan",
      backgroundColor: "#f4f6fb",
      surfaceColor: "#ffffff",
      borderColor: "#e4e9f2",
      textColor: "#0b1736",
      mutedTextColor: "#5b6b86",
      accentColor: "#2152eb",
      accentTextColor: "#ffffff",
      secondaryAccentColor: "#14b8a6",
      buttonRadius: "xl",
    },
  },
  {
    id: "neo-purple",
    label: "Royal Iris",
    config: {
      preset: "neo-purple",
      backgroundColor: "#f6f5ff",
      surfaceColor: "#ffffff",
      borderColor: "#e6e3f5",
      textColor: "#0b1736",
      mutedTextColor: "#5b6b86",
      accentColor: "#6244e8",
      accentTextColor: "#ffffff",
      secondaryAccentColor: "#2152eb",
      buttonRadius: "xl",
    },
  },
  {
    id: "clean-light",
    label: "Industrial Teal",
    config: {
      preset: "clean-light",
      backgroundColor: "#f2f8f8",
      surfaceColor: "#ffffff",
      borderColor: "#dfeceb",
      textColor: "#0b1736",
      mutedTextColor: "#516680",
      accentColor: "#0b7d72",
      accentTextColor: "#ffffff",
      secondaryAccentColor: "#2152eb",
      buttonRadius: "xl",
    },
  },
  {
    id: "warm-paper",
    label: "Amber Industry",
    config: {
      preset: "warm-paper",
      backgroundColor: "#faf7f1",
      surfaceColor: "#ffffff",
      borderColor: "#eee6d8",
      textColor: "#1f1a12",
      mutedTextColor: "#6b5f4e",
      accentColor: "#c2410c",
      accentTextColor: "#ffffff",
      secondaryAccentColor: "#0b1736",
      buttonRadius: "md",
    },
  },
  {
    id: "slate-dark",
    label: "Midnight Navy",
    config: {
      preset: "slate-dark",
      backgroundColor: "#0b1736",
      surfaceColor: "#13224a",
      borderColor: "#24345c",
      textColor: "#f4f6fb",
      mutedTextColor: "#a9b6d3",
      accentColor: "#4f7bff",
      accentTextColor: "#ffffff",
      secondaryAccentColor: "#2dd4bf",
      buttonRadius: "xl",
    },
  },
];

const LEGACY_HARD_BORDERS = new Set(["#0f172a", "#22d3ee"]);

/**
 * Stores saved before the redesign carry neo-brutalism colors (hard #0f172a borders, cyan accent).
 * Map those to the matching corporate preset so old data renders in the new design system.
 */
export function resolveStoreTheme(theme: ThemeConfig): ThemeConfig {
  if (!LEGACY_HARD_BORDERS.has((theme.borderColor || "").toLowerCase())) return theme;
  const preset = THEME_PRESETS.find((p) => p.id === theme.preset) ?? THEME_PRESETS[0];
  return { ...preset.config, buttonRadius: theme.buttonRadius === "none" ? "md" : theme.buttonRadius };
}
