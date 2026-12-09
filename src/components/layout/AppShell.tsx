import React from "react";
import {
  FolderKanban,
  Home,
  Languages,
  Monitor,
  Palette,
  Settings,
  Sparkles,
  SunMoon,
  Layers,
  ZapOff,
} from "lucide-react";
import { useLanguage } from "../../i18n/LanguageContext";
import { useTheme } from "../../theme/ThemeContext";
import type { AppPage } from "../../types/redesk";

interface AppShellProps {
  activePage: AppPage;
  onNavigate: (page: AppPage) => void;
  hasActiveSession: boolean;
  children: React.ReactNode;
}

export const AppShell: React.FC<AppShellProps> = ({
  activePage,
  onNavigate,
  hasActiveSession,
  children,
}) => {
  const { language, toggleLanguage, t } = useLanguage();
  const {
    themeMode,
    setThemeMode,
    surfaceMaterial,
    setSurfaceMaterial,
    enableAnimations,
  } = useTheme();

  const navItems: { id: AppPage; label: string; icon: React.ReactNode; badge?: boolean }[] = [
    { id: "home", label: t.nav.home, icon: <Home size={18} /> },
    {
      id: "session",
      label: t.nav.session,
      icon: <Monitor size={18} />,
      badge: hasActiveSession,
    },
    { id: "files", label: t.nav.files, icon: <FolderKanban size={18} /> },
    { id: "appearance", label: t.nav.appearance, icon: <Palette size={18} /> },
    { id: "settings", label: t.nav.settings, icon: <Settings size={18} /> },
  ];

  const cycleThemeMode = () => {
    const next =
      themeMode === "system"
        ? "light"
        : themeMode === "light"
          ? "dark"
          : "system";
    setThemeMode(next);
  };

  return (
    <div className="app-backdrop flex h-screen w-screen overflow-hidden select-none">
      {/* Left Windows 11 Navigation Rail */}
      <aside className="surface-sidebar flex w-60 shrink-0 flex-col justify-between p-3.5">
        <div>
          {/* Brand Header */}
          <div className="mb-5 flex items-center gap-3 px-2 py-1.5">
            <div
              className="flex h-9 w-9 items-center justify-center rounded-xl font-bold tracking-tight shadow-sm"
              style={{
                backgroundColor: "var(--accent)",
                color: "var(--accent-fg)",
              }}
            >
              R
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-1.5 text-sm font-semibold tracking-tight">
                <span>{t.app.name}</span>
                <span
                  className="rounded-md px-1.5 py-0.5 text-[10px] font-medium"
                  style={{
                    backgroundColor: "var(--accent-soft)",
                    color: "var(--accent)",
                  }}
                >
                  P2P
                </span>
              </div>
              <p
                className="truncate text-[11px]"
                style={{ color: "var(--text-muted)" }}
              >
                {t.app.p2pServerless}
              </p>
            </div>
          </div>

          {/* Primary Navigation */}
          <nav className="flex flex-col gap-1">
            {navItems.map((item) => {
              const active = activePage === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onNavigate(item.id)}
                  className="group relative flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left text-[13px] font-medium cursor-pointer"
                  style={{
                    backgroundColor: active ? "var(--accent-soft)" : "transparent",
                    color: active ? "var(--accent)" : "var(--text-secondary)",
                  }}
                >
                  {active && (
                    <span
                      className="absolute left-0 top-2.5 bottom-2.5 w-1 rounded-r-full"
                      style={{ backgroundColor: "var(--accent)" }}
                    />
                  )}
                  <span className="shrink-0">{item.icon}</span>
                  <span className="flex-1 truncate">{item.label}</span>
                  {item.badge && (
                    <span
                      className="h-2 w-2 rounded-full"
                      style={{ backgroundColor: "var(--status-success)" }}
                    />
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        {/* Quick Controls & Status Footer */}
        <div className="flex flex-col gap-2 pt-3 border-t" style={{ borderColor: "var(--border-subtle)" }}>
          <div className="grid grid-cols-3 gap-1.5">
            <button
              type="button"
              onClick={toggleLanguage}
              title={t.appearance.languageTitle}
              className="surface-card flex items-center justify-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium cursor-pointer"
              style={{ color: "var(--text-primary)" }}
            >
              <Languages size={13} />
              <span>{language.toUpperCase()}</span>
            </button>

            <button
              type="button"
              onClick={cycleThemeMode}
              title={t.appearance.themeModeTitle}
              className="surface-card flex items-center justify-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium cursor-pointer"
              style={{ color: "var(--text-primary)" }}
            >
              <SunMoon size={13} />
              <span className="capitalize">
                {themeMode === "system" ? "Auto" : themeMode}
              </span>
            </button>

            <button
              type="button"
              onClick={() =>
                setSurfaceMaterial(
                  surfaceMaterial === "original" ? "liquid-glass" : "original",
                )
              }
              title={t.appearance.surfaceTitle}
              className="surface-card flex items-center justify-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium cursor-pointer"
              style={{ color: "var(--text-primary)" }}
            >
              {surfaceMaterial === "liquid-glass" ? (
                <Sparkles size={13} />
              ) : (
                <Layers size={13} />
              )}
              <span>{surfaceMaterial === "liquid-glass" ? "Glass" : "Flat"}</span>
            </button>
          </div>

          <div
            className="surface-card flex items-center justify-between px-2.5 py-2 text-[11px]"
            style={{ color: "var(--text-muted)" }}
          >
            <span className="flex items-center gap-1.5 truncate">
              <span
                className="h-2 w-2 shrink-0 rounded-full"
                style={{ backgroundColor: "var(--status-success)" }}
              />
              {t.app.ready}
            </span>
            {!enableAnimations && (
              <span
                title={t.appearance.animationsSavingNotice}
                className="flex items-center gap-1 font-medium"
                style={{ color: "var(--status-warning)" }}
              >
                <ZapOff size={12} />
                ECO
              </span>
            )}
          </div>
        </div>
      </aside>

      {/* Main Content Canvas */}
      <main className="flex-1 overflow-y-auto px-6 py-6">
        <div className="mx-auto max-w-6xl">{children}</div>
      </main>
    </div>
  );
};
