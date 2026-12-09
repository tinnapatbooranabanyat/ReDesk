import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react";
import type {
  AppearanceSettings,
  CustomThemeConfig,
  PaletteId,
  SurfaceMaterial,
  ThemeMode,
} from "../types/redesk";
import { DEFAULT_CUSTOM_THEME, resolvePaletteTokens } from "./palettes";

interface ThemeContextValue extends AppearanceSettings {
  resolvedDark: boolean;
  setThemeMode: (mode: ThemeMode) => void;
  setPaletteId: (paletteId: PaletteId | "custom") => void;
  setCustomTheme: (config: CustomThemeConfig) => void;
  setSurfaceMaterial: (surface: SurfaceMaterial) => void;
  setEnableAnimations: (enabled: boolean) => void;
  applyAppearance: (settings: AppearanceSettings) => void;
}

const STORAGE_KEY = "redesk.appearance.v1";

const DEFAULT_APPEARANCE: AppearanceSettings = {
  themeMode: "system",
  paletteId: "arctic-blue",
  customTheme: DEFAULT_CUSTOM_THEME,
  surfaceMaterial: "original",
  enableAnimations: true,
  language: "en",
};

function loadInitialAppearance(): AppearanceSettings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_APPEARANCE;
    const parsed = JSON.parse(raw) as Partial<AppearanceSettings>;
    return {
      ...DEFAULT_APPEARANCE,
      ...parsed,
      customTheme: {
        ...DEFAULT_CUSTOM_THEME,
        ...(parsed.customTheme ?? {}),
      },
    };
  } catch {
    return DEFAULT_APPEARANCE;
  }
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

export const ThemeProvider: React.FC<{ children: React.ReactNode }> = ({
  children,
}) => {
  const [appearance, setAppearance] = useState<AppearanceSettings>(
    loadInitialAppearance,
  );
  const [systemDark, setSystemDark] = useState<boolean>(() => {
    if (typeof window === "undefined" || !window.matchMedia) return false;
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  });

  useEffect(() => {
    if (typeof window === "undefined" || !window.matchMedia) return;
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = (event: MediaQueryListEvent) => setSystemDark(event.matches);
    setSystemDark(media.matches);
    media.addEventListener("change", listener);
    return () => media.removeEventListener("change", listener);
  }, []);

  const resolvedDark =
    appearance.themeMode === "dark" ||
    (appearance.themeMode === "system" && systemDark);

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(appearance));
    } catch {
      // Ignore storage quota issues in restricted preview environments.
    }
  }, [appearance]);

  useEffect(() => {
    const root = document.documentElement;
    const tokens = resolvePaletteTokens(
      appearance.paletteId,
      appearance.customTheme,
      resolvedDark,
    );

    root.setAttribute("data-theme", resolvedDark ? "dark" : "light");
    root.setAttribute("data-surface", appearance.surfaceMaterial);
    root.setAttribute("data-animations", appearance.enableAnimations ? "on" : "off");
    root.style.colorScheme = resolvedDark ? "dark" : "light";

    const cssVars: Record<string, string> = {
      "--bg-canvas": tokens.bgCanvas,
      "--bg-canvas-alt": tokens.bgCanvasAlt,
      "--bg-surface": tokens.bgSurface,
      "--bg-surface-elevated": tokens.bgSurfaceElevated,
      "--bg-surface-muted": tokens.bgSurfaceMuted,
      "--bg-glass": tokens.bgGlass,
      "--bg-glass-elevated": tokens.bgGlassElevated,
      "--border-subtle": tokens.borderSubtle,
      "--border-strong": tokens.borderStrong,
      "--text-primary": tokens.textPrimary,
      "--text-secondary": tokens.textSecondary,
      "--text-muted": tokens.textMuted,
      "--accent": tokens.accent,
      "--accent-hover": tokens.accentHover,
      "--accent-soft": tokens.accentSoft,
      "--accent-fg": tokens.accentFg,
      "--status-success": tokens.success,
      "--status-warning": tokens.warning,
      "--status-danger": tokens.danger,
      "--glass-specular": tokens.glassSpecular,
      "--glass-shadow": tokens.glassShadow,
    };

    for (const [key, value] of Object.entries(cssVars)) {
      root.style.setProperty(key, value);
    }
  }, [appearance, resolvedDark]);

  const setThemeMode = useCallback((themeMode: ThemeMode) => {
    setAppearance((prev) => ({ ...prev, themeMode }));
  }, []);

  const setPaletteId = useCallback((paletteId: PaletteId | "custom") => {
    setAppearance((prev) => ({ ...prev, paletteId }));
  }, []);

  const setCustomTheme = useCallback((customTheme: CustomThemeConfig) => {
    setAppearance((prev) => ({ ...prev, paletteId: "custom", customTheme }));
  }, []);

  const setSurfaceMaterial = useCallback((surfaceMaterial: SurfaceMaterial) => {
    setAppearance((prev) => ({ ...prev, surfaceMaterial }));
  }, []);

  const setEnableAnimations = useCallback((enableAnimations: boolean) => {
    setAppearance((prev) => ({ ...prev, enableAnimations }));
  }, []);

  const applyAppearance = useCallback((next: AppearanceSettings) => {
    setAppearance(next);
  }, []);

  const value = useMemo<ThemeContextValue>(
    () => ({
      ...appearance,
      resolvedDark,
      setThemeMode,
      setPaletteId,
      setCustomTheme,
      setSurfaceMaterial,
      setEnableAnimations,
      applyAppearance,
    }),
    [
      appearance,
      resolvedDark,
      setThemeMode,
      setPaletteId,
      setCustomTheme,
      setSurfaceMaterial,
      setEnableAnimations,
      applyAppearance,
    ],
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
};

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useTheme must be used inside ThemeProvider");
  return ctx;
}
