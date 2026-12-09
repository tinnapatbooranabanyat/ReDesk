import React from "react";
import {
  Check,
  Cpu,
  Languages,
  Layers,
  Monitor,
  Moon,
  Palette,
  Sliders,
  Sparkles,
  Sun,
} from "lucide-react";
import { useLanguage } from "../i18n/LanguageContext";
import { PALETTE_PRESETS } from "../theme/palettes";
import { useTheme } from "../theme/ThemeContext";
import type { SurfaceMaterial, ThemeMode } from "../types/redesk";

export const AppearancePage: React.FC = () => {
  const { language, setLanguage, t } = useLanguage();
  const {
    themeMode,
    setThemeMode,
    paletteId,
    setPaletteId,
    customTheme,
    setCustomTheme,
    surfaceMaterial,
    setSurfaceMaterial,
    enableAnimations,
    setEnableAnimations,
  } = useTheme();

  const themeModes: { id: ThemeMode; label: string; icon: React.ReactNode }[] = [
    { id: "light", label: t.appearance.modeLight, icon: <Sun size={15} /> },
    { id: "dark", label: t.appearance.modeDark, icon: <Moon size={15} /> },
    { id: "system", label: t.appearance.modeSystem, icon: <Monitor size={15} /> },
  ];

  const surfaceOptions: {
    id: SurfaceMaterial;
    label: string;
    desc: string;
    icon: React.ReactNode;
  }[] = [
    {
      id: "original",
      label: t.appearance.surfaceOriginal,
      desc: t.appearance.surfaceOriginalDesc,
      icon: <Layers size={18} />,
    },
    {
      id: "liquid-glass",
      label: t.appearance.surfaceLiquidGlass,
      desc: t.appearance.surfaceLiquidGlassDesc,
      icon: <Sparkles size={18} />,
    },
  ];

  return (
    <div className="flex flex-col gap-6">
      <header>
        <h1 className="text-xl font-semibold tracking-tight">
          {t.appearance.title}
        </h1>
        <p className="mt-1 text-sm" style={{ color: "var(--text-muted)" }}>
          {t.appearance.subtitle}
        </p>
      </header>

      {/* Top Row: Color Mode + Bilingual Language + Resource Saver Animation Switch */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        {/* Light / Dark / System */}
        <section className="surface-card p-4">
          <h2 className="mb-3 text-sm font-semibold">
            {t.appearance.themeModeTitle}
          </h2>
          <div className="grid grid-cols-3 gap-2">
            {themeModes.map((mode) => {
              const active = themeMode === mode.id;
              return (
                <button
                  key={mode.id}
                  type="button"
                  onClick={() => setThemeMode(mode.id)}
                  className="flex flex-col items-center justify-center gap-1.5 rounded-xl px-2 py-3 text-xs font-medium border cursor-pointer"
                  style={{
                    backgroundColor: active
                      ? "var(--accent-soft)"
                      : "var(--bg-surface-muted)",
                    borderColor: active
                      ? "var(--accent)"
                      : "var(--border-subtle)",
                    color: active ? "var(--accent)" : "var(--text-secondary)",
                  }}
                >
                  {mode.icon}
                  <span className="text-center leading-tight">{mode.label}</span>
                </button>
              );
            })}
          </div>
        </section>

        {/* TH / EN Instant Language Switcher */}
        <section className="surface-card p-4">
          <h2 className="flex items-center gap-2 text-sm font-semibold">
            <Languages size={15} style={{ color: "var(--accent)" }} />
            {t.appearance.languageTitle}
          </h2>
          <p className="mt-1 mb-3 text-xs" style={{ color: "var(--text-muted)" }}>
            {t.appearance.languageDesc}
          </p>
          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={() => setLanguage("en")}
              className="rounded-xl px-3 py-2.5 text-xs font-semibold border cursor-pointer"
              style={{
                backgroundColor:
                  language === "en"
                    ? "var(--accent)"
                    : "var(--bg-surface-muted)",
                borderColor:
                  language === "en" ? "var(--accent)" : "var(--border-subtle)",
                color:
                  language === "en" ? "var(--accent-fg)" : "var(--text-primary)",
              }}
            >
              English (EN)
            </button>
            <button
              type="button"
              onClick={() => setLanguage("th")}
              className="rounded-xl px-3 py-2.5 text-xs font-semibold border cursor-pointer"
              style={{
                backgroundColor:
                  language === "th"
                    ? "var(--accent)"
                    : "var(--bg-surface-muted)",
                borderColor:
                  language === "th" ? "var(--accent)" : "var(--border-subtle)",
                color:
                  language === "th" ? "var(--accent-fg)" : "var(--text-primary)",
              }}
            >
              ภาษาไทย (TH)
            </button>
          </div>
        </section>

        {/* Animation & Resource Saver Switch */}
        <section className="surface-card flex flex-col justify-between p-4">
          <div className="flex items-start justify-between gap-3">
            <div>
              <h2 className="flex items-center gap-2 text-sm font-semibold">
                <Cpu size={15} style={{ color: "var(--accent)" }} />
                {t.appearance.animationsTitle}
              </h2>
              <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
                {t.appearance.animationsDesc}
              </p>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={enableAnimations}
              onClick={() => setEnableAnimations(!enableAnimations)}
              className="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full p-0.5 cursor-pointer"
              style={{
                backgroundColor: enableAnimations
                  ? "var(--accent)"
                  : "var(--border-strong)",
              }}
            >
              <span
                className="inline-block h-5 w-5 rounded-full bg-white shadow"
                style={{
                  transform: enableAnimations
                    ? "translateX(20px)"
                    : "translateX(0px)",
                }}
              />
            </button>
          </div>
          {!enableAnimations && (
            <div
              className="mt-3 rounded-lg px-2.5 py-1.5 text-[11px] font-medium"
              style={{
                backgroundColor: "var(--accent-soft)",
                color: "var(--status-warning)",
              }}
            >
              {t.appearance.animationsSavingNotice}
            </div>
          )}
        </section>
      </div>

      {/* Surface Material Switcher (Original vs Liquid Glass) */}
      <section className="surface-card p-5">
        <h2 className="mb-3 text-sm font-semibold">
          {t.appearance.surfaceTitle}
        </h2>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {surfaceOptions.map((opt) => {
            const active = surfaceMaterial === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                onClick={() => setSurfaceMaterial(opt.id)}
                className="surface-card surface-card-interactive flex items-start gap-3.5 p-4 text-left cursor-pointer"
                style={{
                  borderColor: active ? "var(--accent)" : "var(--border-subtle)",
                  backgroundColor: active
                    ? "var(--accent-soft)"
                    : "var(--bg-surface-muted)",
                }}
              >
                <div
                  className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl"
                  style={{
                    backgroundColor: active
                      ? "var(--accent)"
                      : "var(--bg-surface)",
                    color: active ? "var(--accent-fg)" : "var(--text-secondary)",
                  }}
                >
                  {opt.icon}
                </div>
                <div className="flex-1">
                  <div className="flex items-center justify-between">
                    <span className="text-sm font-semibold">{opt.label}</span>
                    {active && <Check size={16} style={{ color: "var(--accent)" }} />}
                  </div>
                  <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
                    {opt.desc}
                  </p>
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* 10 Built-in Color Palettes */}
      <section className="surface-card p-5">
        <div className="mb-4">
          <h2 className="flex items-center gap-2 text-sm font-semibold">
            <Palette size={16} style={{ color: "var(--accent)" }} />
            {t.appearance.palettesTitle}
          </h2>
          <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
            {t.appearance.palettesDesc}
          </p>
        </div>

        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
          {PALETTE_PRESETS.map((preset) => {
            const active = paletteId === preset.id;
            return (
              <button
                key={preset.id}
                type="button"
                onClick={() => setPaletteId(preset.id)}
                className="surface-card surface-card-interactive flex flex-col gap-2.5 p-3 text-left cursor-pointer"
                style={{
                  borderColor: active ? "var(--accent)" : "var(--border-subtle)",
                  boxShadow: active ? "0 0 0 1px var(--accent)" : undefined,
                }}
              >
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-1">
                    {preset.swatch.map((color, idx) => (
                      <span
                        key={idx}
                        className="h-4 w-4 rounded-full border border-black/10"
                        style={{ backgroundColor: color }}
                      />
                    ))}
                  </div>
                  {active && <Check size={14} style={{ color: "var(--accent)" }} />}
                </div>
                <div className="text-xs font-medium leading-snug">
                  {t.appearance.paletteNames[preset.id]}
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* Custom Theme Builder */}
      <section className="surface-card p-5">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="flex items-center gap-2 text-sm font-semibold">
              <Sliders size={16} style={{ color: "var(--accent)" }} />
              {t.appearance.customThemeTitle}
            </h2>
            <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
              {t.appearance.customThemeDesc}
            </p>
          </div>
          <button
            type="button"
            onClick={() => setPaletteId("custom")}
            className="rounded-xl px-3.5 py-2 text-xs font-semibold cursor-pointer"
            style={{
              backgroundColor:
                paletteId === "custom"
                  ? "var(--accent)"
                  : "var(--bg-surface-muted)",
              color:
                paletteId === "custom"
                  ? "var(--accent-fg)"
                  : "var(--text-primary)",
            }}
          >
            {t.appearance.useCustomTheme}
          </button>
        </div>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
          <label
            className="flex items-center justify-between rounded-xl p-3 border"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <span className="text-xs font-medium">
              {t.appearance.customPrimaryAccent}
            </span>
            <div className="flex items-center gap-2">
              <span className="font-mono-tabular text-xs">
                {customTheme.primaryAccent}
              </span>
              <input
                type="color"
                value={customTheme.primaryAccent}
                onChange={(e) =>
                  setCustomTheme({
                    ...customTheme,
                    primaryAccent: e.target.value,
                  })
                }
                className="h-7 w-9 cursor-pointer rounded border-0 bg-transparent"
              />
            </div>
          </label>

          <label
            className="flex items-center justify-between rounded-xl p-3 border"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <span className="text-xs font-medium">
              {t.appearance.customSurfaceTint}
            </span>
            <div className="flex items-center gap-2">
              <span className="font-mono-tabular text-xs">
                {customTheme.surfaceTint}
              </span>
              <input
                type="color"
                value={customTheme.surfaceTint}
                onChange={(e) =>
                  setCustomTheme({
                    ...customTheme,
                    surfaceTint: e.target.value,
                  })
                }
                className="h-7 w-9 cursor-pointer rounded border-0 bg-transparent"
              />
            </div>
          </label>

          <label
            className="flex flex-col justify-center gap-2 rounded-xl p-3 border"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <div className="flex items-center justify-between">
              <span className="text-xs font-medium">
                {t.appearance.customBorderContrast}
              </span>
              <span className="font-mono-tabular text-xs">
                {Math.round(customTheme.borderContrast * 100)}%
              </span>
            </div>
            <input
              type="range"
              min={0.06}
              max={0.40}
              step={0.02}
              value={customTheme.borderContrast}
              onChange={(e) =>
                setCustomTheme({
                  ...customTheme,
                  borderContrast: Number.parseFloat(e.target.value),
                })
              }
              className="w-full cursor-pointer accent-[var(--accent)]"
            />
          </label>
        </div>
      </section>
    </div>
  );
};
