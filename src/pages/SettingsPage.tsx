import React, { useEffect, useState } from "react";
import {
  Check,
  History,
  KeyRound,
  Network,
  Power,
  Shield,
  Trash2,
} from "lucide-react";
import { useLanguage } from "../i18n/LanguageContext";
import { redeskApi } from "../services/bridge";
import type {
  AppSettings,
  PermissionTier,
  SessionHistoryEntry,
  TrustedDevice,
} from "../types/redesk";

interface SettingsPageProps {
  settings: AppSettings;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onPinUpdated: () => void;
}

const TIERS: PermissionTier[] = [
  "full_access",
  "control_only",
  "view_and_file_only",
  "view_only",
];

export const SettingsPage: React.FC<SettingsPageProps> = ({
  settings,
  onSaveSettings,
  onPinUpdated,
}) => {
  const { t } = useLanguage();
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [newPin, setNewPin] = useState("");
  const [trusted, setTrusted] = useState<TrustedDevice[]>([]);
  const [history, setHistory] = useState<SessionHistoryEntry[]>([]);
  const [savedNotice, setSavedNotice] = useState(false);

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  const reloadSecurity = () => {
    void redeskApi.listTrustedDevices().then(setTrusted).catch(() => {});
    void redeskApi.listSessionHistory().then(setHistory).catch(() => {});
  };

  useEffect(() => {
    reloadSecurity();
  }, []);

  const persist = async (next: AppSettings) => {
    setDraft(next);
    await onSaveSettings(next);
    setSavedNotice(true);
    setTimeout(() => setSavedNotice(false), 1800);
  };

  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">
            {t.settings.title}
          </h1>
          <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
            {t.settings.subtitle}
          </p>
        </div>

        {savedNotice && (
          <span
            className="inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-medium"
            style={{
              backgroundColor: "var(--accent-soft)",
              color: "var(--status-success)",
            }}
          >
            <Check size={14} />
            {t.settings.savedToast}
          </span>
        )}
      </header>

      {/* Windows 11 Startup & System Tray */}
      <section className="surface-card p-5">
        <h2 className="mb-4 flex items-center gap-2 text-sm font-semibold">
          <Power size={16} style={{ color: "var(--accent)" }} />
          {t.settings.windowsIntegrationTitle}
        </h2>

        <div className="flex flex-col gap-3">
          <label className="flex items-center justify-between gap-4 rounded-xl p-3 border cursor-pointer" style={{ borderColor: "var(--border-subtle)" }}>
            <div>
              <div className="text-xs font-semibold">
                {t.settings.startWithWindows}
              </div>
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                {t.settings.startWithWindowsDesc}
              </div>
            </div>
            <input
              type="checkbox"
              checked={draft.startup.enabled}
              onChange={(e) =>
                void persist({
                  ...draft,
                  startup: { ...draft.startup, enabled: e.target.checked },
                })
              }
              className="h-4 w-4 accent-[var(--accent)]"
            />
          </label>

          <label className="flex items-center justify-between gap-4 rounded-xl p-3 border cursor-pointer" style={{ borderColor: "var(--border-subtle)" }}>
            <div>
              <div className="text-xs font-semibold">
                {t.settings.startMinimized}
              </div>
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                {t.settings.startMinimizedDesc}
              </div>
            </div>
            <input
              type="checkbox"
              checked={draft.startup.startMinimized}
              onChange={(e) =>
                void persist({
                  ...draft,
                  startup: {
                    ...draft.startup,
                    startMinimized: e.target.checked,
                  },
                })
              }
              className="h-4 w-4 accent-[var(--accent)]"
            />
          </label>

          <label className="flex items-center justify-between gap-4 rounded-xl p-3 border cursor-pointer" style={{ borderColor: "var(--border-subtle)" }}>
            <div>
              <div className="text-xs font-semibold">
                {t.settings.minimizeToTray}
              </div>
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                {t.settings.minimizeToTrayDesc}
              </div>
            </div>
            <input
              type="checkbox"
              checked={draft.minimizeToTrayOnClose}
              onChange={(e) =>
                void persist({
                  ...draft,
                  minimizeToTrayOnClose: e.target.checked,
                })
              }
              className="h-4 w-4 accent-[var(--accent)]"
            />
          </label>
        </div>
      </section>

      {/* Security & Trusted Keys */}
      <section className="surface-card p-5">
        <h2 className="mb-4 flex items-center gap-2 text-sm font-semibold">
          <Shield size={16} style={{ color: "var(--accent)" }} />
          {t.settings.securityTitle}
        </h2>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          <div className="rounded-xl p-3.5 border" style={{ borderColor: "var(--border-subtle)" }}>
            <div className="mb-2 flex items-center gap-1.5 text-xs font-semibold">
              <KeyRound size={13} style={{ color: "var(--accent)" }} />
              {t.settings.hostPinLabel}
            </div>
            <div className="flex items-center gap-2">
              <input
                type="password"
                value={newPin}
                onChange={(e) => setNewPin(e.target.value)}
                placeholder={t.settings.hostPinPlaceholder}
                className="font-mono-tabular flex-1 rounded-xl px-3 py-2 text-xs outline-none border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
              <button
                type="button"
                disabled={newPin.trim().length < 4}
                onClick={() => {
                  void redeskApi.setAccessPin(newPin.trim()).then(() => {
                    setNewPin("");
                    onPinUpdated();
                  });
                }}
                className="rounded-xl px-3 py-2 text-xs font-semibold cursor-pointer disabled:opacity-45"
                style={{
                  backgroundColor: "var(--accent)",
                  color: "var(--accent-fg)",
                }}
              >
                {t.settings.setPin}
              </button>
              <button
                type="button"
                onClick={() => {
                  void redeskApi.setAccessPin(null).then(onPinUpdated);
                }}
                className="surface-card rounded-xl px-3 py-2 text-xs font-medium cursor-pointer"
                style={{ color: "var(--status-danger)" }}
              >
                {t.settings.clearPin}
              </button>
            </div>
          </div>

          <div className="rounded-xl p-3.5 border" style={{ borderColor: "var(--border-subtle)" }}>
            <div className="mb-2 text-xs font-semibold">
              {t.settings.defaultPermissionLabel}
            </div>
            <select
              value={draft.defaultPermissionTier}
              onChange={(e) =>
                void persist({
                  ...draft,
                  defaultPermissionTier: e.target.value as PermissionTier,
                })
              }
              className="w-full rounded-xl px-3 py-2 text-xs outline-none border"
              style={{
                backgroundColor: "var(--bg-surface-muted)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            >
              {TIERS.map((tier) => (
                <option key={tier} value={tier}>
                  {t.permissions[tier].label}
                </option>
              ))}
            </select>
          </div>
        </div>

        {/* Trusted Devices Table */}
        <div className="mt-4">
          <div className="mb-2 text-xs font-semibold">
            {t.settings.trustedDevicesTitle}
          </div>
          {trusted.length === 0 ? (
            <div className="text-xs" style={{ color: "var(--text-muted)" }}>
              {t.settings.trustedDevicesEmpty}
            </div>
          ) : (
            <div className="flex flex-col gap-2">
              {trusted.map((dev) => (
                <div
                  key={dev.peerId}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-xl p-3 border text-xs"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <div className="font-semibold">{dev.displayName}</div>
                    <div
                      className="font-mono-tabular text-[11px]"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {dev.fingerprint}
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <select
                      value={dev.permissionTier}
                      onChange={(e) => {
                        const tier = e.target.value as PermissionTier;
                        void redeskApi
                          .updateTrustedDeviceTier(dev.peerId, tier)
                          .then(reloadSecurity);
                      }}
                      className="rounded-lg px-2 py-1 text-xs border"
                      style={{
                        backgroundColor: "var(--bg-surface-muted)",
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-primary)",
                      }}
                    >
                      {TIERS.map((tier) => (
                        <option key={tier} value={tier}>
                          {t.permissions[tier].label}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      onClick={() => {
                        void redeskApi
                          .revokeTrustedDevice(dev.peerId)
                          .then(reloadSecurity);
                      }}
                      className="inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs font-medium cursor-pointer"
                      style={{ color: "var(--status-danger)" }}
                    >
                      <Trash2 size={12} />
                      {t.settings.revokeTrust}
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>

      {/* Network & Session History */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        <section className="surface-card p-5">
          <h2 className="mb-4 flex items-center gap-2 text-sm font-semibold">
            <Network size={16} style={{ color: "var(--accent)" }} />
            {t.settings.networkTitle}
          </h2>
          <div className="flex flex-col gap-3 text-xs">
            <label className="flex items-center justify-between gap-4">
              <span>{t.settings.quicPortLabel}</span>
              <input
                type="number"
                min={1024}
                max={65535}
                value={draft.quicPort}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    quicPort: Number.parseInt(e.target.value, 10) || 21118,
                  })
                }
                onBlur={() => void persist(draft)}
                className="font-mono-tabular w-28 rounded-xl px-3 py-1.5 text-right border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
            </label>

            <label className="flex items-center justify-between gap-4 cursor-pointer">
              <span>{t.settings.enableMdns}</span>
              <input
                type="checkbox"
                checked={draft.enableMdns}
                onChange={(e) =>
                  void persist({ ...draft, enableMdns: e.target.checked })
                }
                className="h-4 w-4 accent-[var(--accent)]"
              />
            </label>

            <div>
              <div className="mb-1" style={{ color: "var(--text-muted)" }}>
                {t.settings.stunServersLabel}
              </div>
              <div
                className="font-mono-tabular rounded-xl p-2.5 text-[11px] border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {draft.stunServers.join(" · ")}
              </div>
            </div>
          </div>
        </section>

        <section className="surface-card p-5">
          <div className="mb-3 flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold">
              <History size={16} style={{ color: "var(--accent)" }} />
              {t.settings.historyTitle}
            </h2>
            {history.length > 0 && (
              <button
                type="button"
                onClick={() => {
                  void redeskApi.clearSessionHistory().then(reloadSecurity);
                }}
                className="text-xs font-medium cursor-pointer"
                style={{ color: "var(--status-danger)" }}
              >
                {t.settings.clearHistory}
              </button>
            )}
          </div>

          {history.length === 0 ? (
            <div className="text-xs" style={{ color: "var(--text-muted)" }}>
              {t.settings.historyEmpty}
            </div>
          ) : (
            <div className="flex max-h-48 flex-col gap-2 overflow-y-auto">
              {history.map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between rounded-xl px-3 py-2 border text-xs"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <div className="font-semibold">{item.peerName}</div>
                    <div
                      className="font-mono-tabular text-[11px]"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {item.direction} · {item.endpoint}
                    </div>
                  </div>
                  <span
                    className="rounded-md px-2 py-0.5 text-[11px]"
                    style={{
                      backgroundColor: "var(--bg-surface-muted)",
                      color: "var(--text-secondary)",
                    }}
                  >
                    {t.permissions[item.permissionTier].label}
                  </span>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
