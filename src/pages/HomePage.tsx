import React, { useState } from "react";
import {
  Check,
  Copy,
  FolderKanban,
  Laptop,
  Monitor,
  Pin,
  Plus,
  RefreshCw,
  ShieldCheck,
  Wifi,
} from "lucide-react";
import { useLanguage } from "../i18n/LanguageContext";
import type { DeviceIdentity, FavoriteDevice, LanPeer } from "../types/redesk";

interface HomePageProps {
  device: DeviceIdentity;
  favorites: FavoriteDevice[];
  lanPeers: LanPeer[];
  onRefreshPairing?: () => void;
  onConnectTarget?: (target: string, pin: string | null, mode: "desktop" | "files") => void;
}

export const HomePage: React.FC<HomePageProps> = ({
  device,
  favorites,
  lanPeers,
  onRefreshPairing,
  onConnectTarget,
}) => {
  const { t } = useLanguage();
  const [target, setTarget] = useState("");
  const [pin, setPin] = useState("");
  const [copiedField, setCopiedField] = useState<string | null>(null);

  const copyText = async (key: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedField(key);
      setTimeout(() => setCopiedField(null), 1600);
    } catch {
      // Clipboard blocked in restricted context
    }
  };

  return (
    <div className="flex flex-col gap-6">
      {/* Top Grid: This Device + Quick Connect */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
        {/* This Device Connection Info */}
        <section className="surface-card p-5 lg:col-span-7">
          <div className="mb-4 flex items-start justify-between gap-4">
            <div className="flex items-center gap-3">
              <div
                className="flex h-10 w-10 items-center justify-center rounded-xl"
                style={{
                  backgroundColor: "var(--accent-soft)",
                  color: "var(--accent)",
                }}
              >
                <Laptop size={20} />
              </div>
              <div>
                <h1 className="text-base font-semibold tracking-tight">
                  {t.home.thisDeviceTitle}
                </h1>
                <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                  {t.home.thisDeviceSubtitle}
                </p>
              </div>
            </div>

            <span
              className="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium"
              style={{
                backgroundColor: "var(--accent-soft)",
                color: "var(--accent)",
              }}
            >
              <ShieldCheck size={13} />
              {device.hasAccessPin
                ? t.home.accessPinSet
                : t.home.accessPinUnset}
            </span>
          </div>

          {/* Pairing Code Box */}
          <div
            className="mb-4 rounded-xl p-3.5 border"
            style={{
              backgroundColor: "var(--bg-surface-muted)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="mb-1.5 flex items-center justify-between">
              <span
                className="text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                {t.home.pairingCodeLabel}
              </span>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={onRefreshPairing}
                  className="inline-flex items-center gap-1 rounded-lg px-2 py-1 text-xs font-medium cursor-pointer"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <RefreshCw size={12} />
                  {t.common.refresh}
                </button>
                <button
                  type="button"
                  onClick={() => copyText("pairing", device.pairingCode)}
                  className="inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs font-medium cursor-pointer"
                  style={{
                    backgroundColor: "var(--accent)",
                    color: "var(--accent-fg)",
                  }}
                >
                  {copiedField === "pairing" ? (
                    <>
                      <Check size={12} />
                      {t.common.copied}
                    </>
                  ) : (
                    <>
                      <Copy size={12} />
                      {t.common.copy}
                    </>
                  )}
                </button>
              </div>
            </div>
            <div className="font-mono-tabular truncate text-sm font-semibold tracking-wide">
              {device.pairingCode}
            </div>
            <p className="mt-1 text-[11px]" style={{ color: "var(--text-muted)" }}>
              {t.home.pairingCodeHint}
            </p>
          </div>

          {/* LAN / STUN / Fingerprint Row */}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div
              className="rounded-xl p-3 border"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                {t.home.lanIpLabel}
              </div>
              <div className="font-mono-tabular mt-1 truncate text-xs font-semibold">
                {(device.lanAddresses[0] ?? "127.0.0.1") + ":" + device.quicPort}
              </div>
            </div>

            <div
              className="rounded-xl p-3 border"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                {t.home.publicEndpointLabel}
              </div>
              <div className="font-mono-tabular mt-1 truncate text-xs font-semibold">
                {device.publicEndpoint ?? t.common.lan}
              </div>
            </div>

            <div
              className="rounded-xl p-3 border"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                {t.home.fingerprintLabel}
              </div>
              <div className="font-mono-tabular mt-1 truncate text-xs font-semibold">
                {device.fingerprint}
              </div>
            </div>
          </div>
        </section>

        {/* Quick Connect Bar */}
        <section className="surface-card flex flex-col justify-between p-5 lg:col-span-5">
          <div>
            <h2 className="text-base font-semibold tracking-tight">
              {t.home.quickConnectTitle}
            </h2>
            <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
              {t.home.quickConnectHint}
            </p>

            <div className="mt-4 flex flex-col gap-2.5">
              <input
                type="text"
                value={target}
                onChange={(e) => setTarget(e.target.value)}
                placeholder={t.home.quickConnectPlaceholder}
                className="font-mono-tabular w-full rounded-xl px-3.5 py-2.5 text-sm outline-none border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
              <input
                type="password"
                value={pin}
                onChange={(e) => setPin(e.target.value)}
                placeholder={t.home.quickConnectPinPlaceholder}
                className="font-mono-tabular w-full rounded-xl px-3.5 py-2 text-sm outline-none border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
            </div>
          </div>

          <div className="mt-4 grid grid-cols-2 gap-2.5">
            <button
              type="button"
              disabled={!target.trim()}
              onClick={() =>
                onConnectTarget?.(target.trim(), pin.trim() || null, "desktop")
              }
              className="flex items-center justify-center gap-2 rounded-xl px-4 py-2.5 text-sm font-medium cursor-pointer disabled:opacity-50"
              style={{
                backgroundColor: "var(--accent)",
                color: "var(--accent-fg)",
              }}
            >
              <Monitor size={16} />
              {t.home.connectDesktop}
            </button>
            <button
              type="button"
              disabled={!target.trim()}
              onClick={() =>
                onConnectTarget?.(target.trim(), pin.trim() || null, "files")
              }
              className="surface-card flex items-center justify-center gap-2 rounded-xl px-4 py-2.5 text-sm font-medium cursor-pointer disabled:opacity-50"
              style={{ color: "var(--text-primary)" }}
            >
              <FolderKanban size={16} />
              {t.home.connectFiles}
            </button>
          </div>
        </section>
      </div>

      {/* Pinned / Favorite Devices Grid */}
      <section className="surface-card p-5">
        <div className="mb-4 flex items-center justify-between gap-3">
          <div>
            <h2 className="flex items-center gap-2 text-base font-semibold tracking-tight">
              <Pin size={16} style={{ color: "var(--accent)" }} />
              {t.home.pinnedFavoritesTitle}
            </h2>
            <p className="text-xs" style={{ color: "var(--text-muted)" }}>
              {t.home.pinnedFavoritesSubtitle}
            </p>
          </div>
          <button
            type="button"
            className="surface-card inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-medium cursor-pointer"
            style={{ color: "var(--text-primary)" }}
          >
            <Plus size={14} />
            {t.home.addFavorite}
          </button>
        </div>

        {favorites.length === 0 ? (
          <div
            className="rounded-xl border border-dashed p-6 text-center"
            style={{ borderColor: "var(--border-strong)" }}
          >
            <div className="text-sm font-medium">{t.home.emptyFavorites}</div>
            <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
              {t.home.emptyFavoritesAction}
            </p>
          </div>
        ) : (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {favorites.map((fav) => (
              <div
                key={fav.id}
                className="surface-card surface-card-interactive p-4"
              >
                <div className="flex items-start justify-between">
                  <div>
                    <div className="text-sm font-semibold">{fav.alias}</div>
                    <div
                      className="font-mono-tabular text-xs"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {fav.hostAddress}:{fav.port}
                    </div>
                  </div>
                  <span
                    className="rounded-md px-2 py-0.5 text-[11px] font-medium"
                    style={{
                      backgroundColor: "var(--accent-soft)",
                      color: "var(--accent)",
                    }}
                  >
                    {fav.tag || t.common.lan}
                  </span>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* Discovered LAN Peers Strip */}
      <section className="surface-card p-5">
        <div className="mb-3 flex items-center justify-between">
          <div>
            <h2 className="flex items-center gap-2 text-base font-semibold tracking-tight">
              <Wifi size={16} style={{ color: "var(--status-success)" }} />
              {t.home.lanPeersTitle}
            </h2>
            <p className="text-xs" style={{ color: "var(--text-muted)" }}>
              {t.home.lanPeersSubtitle}
            </p>
          </div>
        </div>

        {lanPeers.length === 0 ? (
          <div className="text-xs" style={{ color: "var(--text-muted)" }}>
            {t.home.emptyLanPeers}
          </div>
        ) : (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {lanPeers.map((peer) => (
              <div key={peer.peerId} className="surface-card p-3.5">
                <div className="text-sm font-semibold">{peer.displayName}</div>
                <div
                  className="font-mono-tabular text-xs"
                  style={{ color: "var(--text-muted)" }}
                >
                  {(peer.addresses[0] ?? "") + ":" + peer.port}
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
};
