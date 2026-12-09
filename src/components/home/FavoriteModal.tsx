import React, { useState } from "react";
import { Pin, X } from "lucide-react";
import { useLanguage } from "../../i18n/LanguageContext";
import type { FavoriteDevice, PermissionTier } from "../../types/redesk";

interface FavoriteModalProps {
  initial?: Partial<FavoriteDevice> | null;
  onClose: () => void;
  onSave: (data: {
    id?: string;
    peerId: string;
    alias: string;
    tag: string;
    hostAddress: string;
    port: number;
    pairingCode: string | null;
    permissionTier: PermissionTier;
    savedPin: string | null;
  }) => void;
}

const TIERS: PermissionTier[] = [
  "full_access",
  "control_only",
  "view_and_file_only",
  "view_only",
];

export const FavoriteModal: React.FC<FavoriteModalProps> = ({
  initial,
  onClose,
  onSave,
}) => {
  const { t } = useLanguage();
  const [alias, setAlias] = useState(initial?.alias ?? "");
  const [tag, setTag] = useState(initial?.tag ?? "Workstation");
  const [hostAddress, setHostAddress] = useState(initial?.hostAddress ?? "");
  const [port, setPort] = useState(String(initial?.port ?? 21118));
  const [pairingCode, setPairingCode] = useState(initial?.pairingCode ?? "");
  const [permissionTier, setPermissionTier] = useState<PermissionTier>(
    initial?.permissionTier ?? "full_access",
  );
  const [savedPin, setSavedPin] = useState(initial?.savedPin ?? "");

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!alias.trim() || (!hostAddress.trim() && !pairingCode.trim())) return;
    onSave({
      id: initial?.id,
      peerId:
        initial?.peerId ||
        `fav-${hostAddress.trim() || crypto.randomUUID().slice(0, 8)}`,
      alias: alias.trim(),
      tag: tag.trim() || "Work",
      hostAddress: hostAddress.trim() || "0.0.0.0",
      port: Number.parseInt(port, 10) || 21118,
      pairingCode: pairingCode.trim() || null,
      permissionTier,
      savedPin: savedPin.trim() || null,
    });
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <form
        onSubmit={handleSubmit}
        className="surface-card-elevated w-full max-w-md p-5"
      >
        <div className="mb-4 flex items-center justify-between">
          <h3 className="flex items-center gap-2 text-base font-semibold">
            <Pin size={16} style={{ color: "var(--accent)" }} />
            {initial?.id ? t.home.editFavorite : t.home.addFavorite}
          </h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1 cursor-pointer"
          >
            <X size={16} />
          </button>
        </div>

        <div className="flex flex-col gap-3">
          <div className="grid grid-cols-2 gap-2.5">
            <label className="flex flex-col gap-1 text-xs">
              <span style={{ color: "var(--text-secondary)" }}>
                {t.home.aliasLabel}
              </span>
              <input
                required
                value={alias}
                onChange={(e) => setAlias(e.target.value)}
                className="rounded-xl px-3 py-2 text-xs outline-none border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs">
              <span style={{ color: "var(--text-secondary)" }}>
                {t.home.tagLabel}
              </span>
              <input
                value={tag}
                onChange={(e) => setTag(e.target.value)}
                className="rounded-xl px-3 py-2 text-xs outline-none border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
          </div>

          <div className="grid grid-cols-3 gap-2.5">
            <label className="col-span-2 flex flex-col gap-1 text-xs">
              <span style={{ color: "var(--text-secondary)" }}>
                {t.home.addressLabel}
              </span>
              <input
                value={hostAddress}
                onChange={(e) => setHostAddress(e.target.value)}
                placeholder="192.168.1.50"
                className="font-mono-tabular rounded-xl px-3 py-2 text-xs outline-none border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs">
              <span style={{ color: "var(--text-secondary)" }}>
                {t.home.portLabel}
              </span>
              <input
                type="number"
                min={1}
                max={65535}
                value={port}
                onChange={(e) => setPort(e.target.value)}
                className="font-mono-tabular rounded-xl px-3 py-2 text-xs outline-none border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
          </div>

          <label className="flex flex-col gap-1 text-xs">
            <span style={{ color: "var(--text-secondary)" }}>
              {t.home.pairingCodeLabel}
            </span>
            <input
              value={pairingCode}
              onChange={(e) => setPairingCode(e.target.value)}
              placeholder="RDK1-..."
              className="font-mono-tabular rounded-xl px-3 py-2 text-xs outline-none border"
              style={{
                backgroundColor: "var(--bg-surface-muted)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            />
          </label>

          <div className="grid grid-cols-2 gap-2.5">
            <label className="flex flex-col gap-1 text-xs">
              <span style={{ color: "var(--text-secondary)" }}>
                {t.home.defaultTierLabel}
              </span>
              <select
                value={permissionTier}
                onChange={(e) =>
                  setPermissionTier(e.target.value as PermissionTier)
                }
                className="rounded-xl px-3 py-2 text-xs outline-none border"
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
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span style={{ color: "var(--text-secondary)" }}>
                {t.home.savedPinLabel}
              </span>
              <input
                type="password"
                value={savedPin}
                onChange={(e) => setSavedPin(e.target.value)}
                className="font-mono-tabular rounded-xl px-3 py-2 text-xs outline-none border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
          </div>
        </div>

        <div className="mt-5 flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="surface-card rounded-xl px-4 py-2 text-xs font-medium cursor-pointer"
          >
            {t.common.cancel}
          </button>
          <button
            type="submit"
            className="rounded-xl px-4 py-2 text-xs font-semibold cursor-pointer"
            style={{
              backgroundColor: "var(--accent)",
              color: "var(--accent-fg)",
            }}
          >
            {t.common.save}
          </button>
        </div>
      </form>
    </div>
  );
};
