import React, { useEffect, useState } from "react";
import {
  Check,
  Eye,
  FolderUp,
  KeyRound,
  MousePointer,
  Shield,
  ShieldAlert,
  Wifi,
  X,
} from "lucide-react";
import { useLanguage } from "../../i18n/LanguageContext";
import type { IncomingConnectionRequest, PermissionTier } from "../../types/redesk";

interface ApprovalModalProps {
  request: IncomingConnectionRequest;
  onRespond: (
    requestId: string,
    accepted: boolean,
    permissionTier: PermissionTier,
    rememberDevice: boolean,
  ) => void;
}

const TIERS: PermissionTier[] = [
  "full_access",
  "control_only",
  "view_and_file_only",
  "view_only",
];

export const ApprovalModal: React.FC<ApprovalModalProps> = ({
  request,
  onRespond,
}) => {
  const { t } = useLanguage();
  const [selectedTier, setSelectedTier] = useState<PermissionTier>(
    request.requestedTier,
  );
  const [remember, setRemember] = useState(false);
  const [secondsLeft, setSecondsLeft] = useState(request.timeoutSeconds || 45);

  useEffect(() => {
    setSelectedTier(request.requestedTier);
    setRemember(false);
    setSecondsLeft(request.timeoutSeconds || 45);
  }, [request]);

  useEffect(() => {
    const id = window.setInterval(() => {
      setSecondsLeft((prev) => {
        if (prev <= 1) {
          window.clearInterval(id);
          onRespond(request.requestId, false, selectedTier, false);
          return 0;
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [request.requestId, selectedTier, onRespond]);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4">
      <div className="surface-card-elevated w-full max-w-xl p-6">
        {/* Header */}
        <div className="flex items-start justify-between gap-4">
          <div className="flex items-center gap-3">
            <div
              className="flex h-11 w-11 items-center justify-center rounded-2xl"
              style={{
                backgroundColor: "var(--accent-soft)",
                color: "var(--accent)",
              }}
            >
              <ShieldAlert size={22} />
            </div>
            <div>
              <h2 className="text-base font-semibold tracking-tight">
                {t.approval.title}
              </h2>
              <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                {t.approval.subtitle}
              </p>
            </div>
          </div>

          <span
            className="font-mono-tabular rounded-full px-2.5 py-1 text-xs font-semibold"
            style={{
              backgroundColor: "var(--bg-surface-muted)",
              color: "var(--text-secondary)",
            }}
          >
            {secondsLeft}s
          </span>
        </div>

        {/* Requester Metadata */}
        <div
          className="mt-4 grid grid-cols-1 gap-3 rounded-xl p-3.5 border sm:grid-cols-3"
          style={{
            backgroundColor: "var(--bg-surface-muted)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div>
            <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
              {t.approval.requesterLabel}
            </div>
            <div className="mt-0.5 truncate text-sm font-semibold">
              {request.displayName}
            </div>
          </div>

          <div>
            <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
              {t.approval.endpointLabel}
            </div>
            <div className="font-mono-tabular mt-0.5 flex items-center gap-1.5 text-xs font-medium">
              <span>{request.remoteAddress}</span>
              {request.isLan && (
                <span
                  className="inline-flex items-center gap-0.5 rounded px-1.5 py-0.5 text-[10px]"
                  style={{
                    backgroundColor: "var(--accent-soft)",
                    color: "var(--accent)",
                  }}
                >
                  <Wifi size={10} />
                  {t.common.lan}
                </span>
              )}
            </div>
          </div>

          <div>
            <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
              {t.approval.fingerprintLabel}
            </div>
            <div className="font-mono-tabular mt-0.5 truncate text-xs font-semibold">
              {request.fingerprint}
            </div>
          </div>
        </div>

        {/* PIN verification pill */}
        <div className="mt-3 flex items-center gap-2">
          <span
            className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-medium"
            style={{
              backgroundColor: "var(--bg-surface-muted)",
              color: request.pinVerified
                ? "var(--status-success)"
                : "var(--text-muted)",
            }}
          >
            <KeyRound size={12} />
            {request.pinVerified
              ? t.approval.pinBadgeVerified
              : t.approval.pinBadgeNone}
          </span>
        </div>

        {/* 4-Tier Permission Selector */}
        <div className="mt-4">
          <div className="mb-2 text-xs font-semibold">
            {t.approval.selectTierTitle}
          </div>
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            {TIERS.map((tier) => {
              const info = t.permissions[tier];
              const active = selectedTier === tier;
              const allowsInput =
                tier === "full_access" || tier === "control_only";
              const allowsFiles =
                tier === "full_access" || tier === "view_and_file_only";
              return (
                <button
                  key={tier}
                  type="button"
                  onClick={() => setSelectedTier(tier)}
                  className="flex flex-col gap-1.5 rounded-xl p-3 text-left border cursor-pointer"
                  style={{
                    backgroundColor: active
                      ? "var(--accent-soft)"
                      : "var(--bg-surface-muted)",
                    borderColor: active
                      ? "var(--accent)"
                      : "var(--border-subtle)",
                  }}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span
                      className="text-xs font-semibold"
                      style={{
                        color: active ? "var(--accent)" : "var(--text-primary)",
                      }}
                    >
                      {info.label}
                    </span>
                    {active && <Check size={14} style={{ color: "var(--accent)" }} />}
                  </div>
                  <p className="text-[11px] leading-snug" style={{ color: "var(--text-muted)" }}>
                    {info.description}
                  </p>
                  <div className="mt-1 flex items-center gap-2 text-[10px] font-medium">
                    <span className="inline-flex items-center gap-1" style={{ color: "var(--status-success)" }}>
                      <Eye size={11} /> {info.canView}
                    </span>
                    <span
                      className="inline-flex items-center gap-1"
                      style={{
                        color: allowsInput
                          ? "var(--status-success)"
                          : "var(--text-muted)",
                      }}
                    >
                      <MousePointer size={11} /> {info.canControl}
                    </span>
                    <span
                      className="inline-flex items-center gap-1"
                      style={{
                        color: allowsFiles
                          ? "var(--status-success)"
                          : "var(--text-muted)",
                      }}
                    >
                      <FolderUp size={11} /> {info.canTransfer}
                    </span>
                  </div>
                </button>
              );
            })}
          </div>
        </div>

        {/* Remember Device & Permission */}
        <label
          className="mt-4 flex items-start gap-3 rounded-xl p-3 border cursor-pointer"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <input
            type="checkbox"
            checked={remember}
            onChange={(e) => setRemember(e.target.checked)}
            className="mt-0.5 h-4 w-4 accent-[var(--accent)]"
          />
          <div>
            <div className="flex items-center gap-1.5 text-xs font-semibold">
              <Shield size={13} style={{ color: "var(--accent)" }} />
              {t.approval.rememberDevice}
            </div>
            <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
              {t.approval.rememberHint}
            </div>
          </div>
        </label>

        {/* Actions */}
        <div className="mt-5 flex items-center justify-end gap-2.5">
          <button
            type="button"
            onClick={() =>
              onRespond(request.requestId, false, selectedTier, false)
            }
            className="surface-card inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-xs font-semibold cursor-pointer"
            style={{ color: "var(--status-danger)" }}
          >
            <X size={14} />
            {t.approval.decline}
          </button>

          <button
            type="button"
            onClick={() =>
              onRespond(request.requestId, true, selectedTier, remember)
            }
            className="inline-flex items-center gap-1.5 rounded-xl px-5 py-2 text-xs font-semibold cursor-pointer"
            style={{
              backgroundColor: "var(--accent)",
              color: "var(--accent-fg)",
            }}
          >
            <Check size={14} />
            {t.approval.accept}
          </button>
        </div>
      </div>
    </div>
  );
};
