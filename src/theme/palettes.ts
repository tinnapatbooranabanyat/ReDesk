import type { CustomThemeConfig, PaletteId } from "../types/redesk";

export interface ThemeTokens {
  bgCanvas: string;
  bgCanvasAlt: string;
  bgSurface: string;
  bgSurfaceElevated: string;
  bgSurfaceMuted: string;
  bgGlass: string;
  bgGlassElevated: string;
  borderSubtle: string;
  borderStrong: string;
  textPrimary: string;
  textSecondary: string;
  textMuted: string;
  accent: string;
  accentHover: string;
  accentSoft: string;
  accentFg: string;
  success: string;
  warning: string;
  danger: string;
  glassSpecular: string;
  glassShadow: string;
}

export interface PalettePreset {
  id: PaletteId;
  swatch: [string, string, string];
  light: ThemeTokens;
  dark: ThemeTokens;
}

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace("#", "").trim();
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((ch) => ch + ch)
          .join("")
      : clean.padEnd(6, "0").slice(0, 6);
  const num = Number.parseInt(full, 16);
  if (Number.isNaN(num)) return [0, 120, 212];
  return [(num >> 16) & 255, (num >> 8) & 255, num & 255];
}

function rgbToHex(r: number, g: number, b: number): string {
  const clamp = (n: number) => Math.max(0, Math.min(255, Math.round(n)));
  return (
    "#" +
    [clamp(r), clamp(g), clamp(b)]
      .map((v) => v.toString(16).padStart(2, "0"))
      .join("")
  );
}

function mixHex(a: string, b: string, t: number): string {
  const [ar, ag, ab] = hexToRgb(a);
  const [br, bg, bb] = hexToRgb(b);
  return rgbToHex(ar + (br - ar) * t, ag + (bg - ag) * t, ab + (bb - ab) * t);
}

function rgba(hex: string, alpha: number): string {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(3)})`;
}

function contrastForeground(hex: string): string {
  const [r, g, b] = hexToRgb(hex);
  const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  return luminance > 0.62 ? "#0b1220" : "#ffffff";
}

function buildPalette(
  id: PaletteId,
  accentLight: string,
  accentDark: string,
  tintLight: string,
  tintDark: string,
  swatch: [string, string, string],
): PalettePreset {
  const lightCanvas = mixHex("#f4f6f9", tintLight, 0.14);
  const lightCanvasAlt = mixHex("#eaeff5", tintLight, 0.20);
  const lightSurface = mixHex("#ffffff", tintLight, 0.04);
  const lightElevated = "#ffffff";
  const lightMuted = mixHex("#eff3f8", tintLight, 0.12);

  const darkCanvas = mixHex("#0b0f17", tintDark, 0.22);
  const darkCanvasAlt = mixHex("#111827", tintDark, 0.24);
  const darkSurface = mixHex("#131a26", tintDark, 0.18);
  const darkElevated = mixHex("#192232", tintDark, 0.20);
  const darkMuted = mixHex("#1c2638", tintDark, 0.18);

  return {
    id,
    swatch,
    light: {
      bgCanvas: lightCanvas,
      bgCanvasAlt: lightCanvasAlt,
      bgSurface: lightSurface,
      bgSurfaceElevated: lightElevated,
      bgSurfaceMuted: lightMuted,
      bgGlass: rgba(lightSurface, 0.72),
      bgGlassElevated: rgba(lightElevated, 0.80),
      borderSubtle: rgba("#0f172a", 0.10),
      borderStrong: rgba("#0f172a", 0.18),
      textPrimary: "#0f172a",
      textSecondary: "#334155",
      textMuted: "#64748b",
      accent: accentLight,
      accentHover: mixHex(accentLight, "#000000", 0.14),
      accentSoft: rgba(accentLight, 0.13),
      accentFg: contrastForeground(accentLight),
      success: "#10893e",
      warning: "#c26d00",
      danger: "#c42b1c",
      glassSpecular: "rgba(255, 255, 255, 0.85)",
      glassShadow: "rgba(15, 23, 42, 0.10)",
    },
    dark: {
      bgCanvas: darkCanvas,
      bgCanvasAlt: darkCanvasAlt,
      bgSurface: darkSurface,
      bgSurfaceElevated: darkElevated,
      bgSurfaceMuted: darkMuted,
      bgGlass: rgba(darkSurface, 0.68),
      bgGlassElevated: rgba(darkElevated, 0.78),
      borderSubtle: rgba("#e2e8f0", 0.10),
      borderStrong: rgba("#e2e8f0", 0.19),
      textPrimary: "#f1f5f9",
      textSecondary: "#cbd5e1",
      textMuted: "#94a3b8",
      accent: accentDark,
      accentHover: mixHex(accentDark, "#ffffff", 0.14),
      accentSoft: rgba(accentDark, 0.18),
      accentFg: contrastForeground(accentDark),
      success: "#34d399",
      warning: "#fbbf24",
      danger: "#f87171",
      glassSpecular: "rgba(255, 255, 255, 0.16)",
      glassShadow: "rgba(0, 0, 0, 0.42)",
    },
  };
}

export const PALETTE_PRESETS: PalettePreset[] = [
  buildPalette("arctic-blue", "#0067c0", "#4cc2ff", "#dbeafe", "#0f2744", ["#0067c0", "#4cc2ff", "#dbeafe"]),
  buildPalette("graphite-mono", "#334155", "#cbd5e1", "#e2e8f0", "#1e293b", ["#334155", "#94a3b8", "#f1f5f9"]),
  buildPalette("emerald-mint", "#0d7a52", "#34d399", "#d1fae5", "#0b2e22", ["#0d7a52", "#34d399", "#d1fae5"]),
  buildPalette("sunset-coral", "#d94e34", "#fb7185", "#ffe4de", "#381519", ["#d94e34", "#fb7185", "#ffe4de"]),
  buildPalette("royal-violet", "#6d28d9", "#a78bfa", "#ede9fe", "#21153d", ["#6d28d9", "#a78bfa", "#ede9fe"]),
  buildPalette("amber-gold", "#b45309", "#fbbf24", "#fef3c7", "#33220a", ["#b45309", "#fbbf24", "#fef3c7"]),
  buildPalette("rose-quartz", "#be185d", "#f472b6", "#fce7f3", "#361224", ["#be185d", "#f472b6", "#fce7f3"]),
  buildPalette("ocean-teal", "#0f766e", "#2dd4bf", "#ccfbf1", "#0c2c2a", ["#0f766e", "#2dd4bf", "#ccfbf1"]),
  buildPalette("crimson-ruby", "#b91c1c", "#f87171", "#fee2e2", "#381212", ["#b91c1c", "#f87171", "#fee2e2"]),
  buildPalette("indigo-night", "#3730a3", "#818cf8", "#e0e7ff", "#13173a", ["#3730a3", "#818cf8", "#e0e7ff"]),
];

export const DEFAULT_CUSTOM_THEME: CustomThemeConfig = {
  primaryAccent: "#0067c0",
  surfaceTint: "#dbeafe",
  borderContrast: 0.12,
};

export function buildCustomTokens(
  config: CustomThemeConfig,
  isDark: boolean,
): ThemeTokens {
  const accentLight = config.primaryAccent || "#0067c0";
  const accentDark = mixHex(accentLight, "#ffffff", 0.30);
  const tint = config.surfaceTint || "#dbeafe";
  const borderAlpha = Math.max(0.05, Math.min(0.45, config.borderContrast || 0.12));

  const preset = buildPalette(
    "arctic-blue",
    accentLight,
    accentDark,
    tint,
    mixHex(tint, "#090d16", 0.72),
    [accentLight, tint, accentDark],
  );
  const base = isDark ? preset.dark : preset.light;
  const borderColor = isDark ? "#e2e8f0" : "#0f172a";

  return {
    ...base,
    borderSubtle: rgba(borderColor, borderAlpha),
    borderStrong: rgba(borderColor, Math.min(0.65, borderAlpha * 1.8)),
  };
}

export function resolvePaletteTokens(
  paletteId: PaletteId | "custom",
  customTheme: CustomThemeConfig,
  isDark: boolean,
): ThemeTokens {
  if (paletteId === "custom") {
    return buildCustomTokens(customTheme, isDark);
  }
  const found =
    PALETTE_PRESETS.find((item) => item.id === paletteId) ?? PALETTE_PRESETS[0];
  return isDark ? found.dark : found.light;
}
