import React from "react";
import {
  ArrowDownLeft,
  ArrowUpRight,
  CheckCircle2,
  ShieldCheck,
  X,
} from "lucide-react";
import { useLanguage } from "../../i18n/LanguageContext";
import type { FileTransferProgress } from "../../types/redesk";
import { formatBytes } from "./FilePane";

interface TransferQueueProps {
  transfers: FileTransferProgress[];
  onCancel: (transferId: string) => void;
}

export const TransferQueue: React.FC<TransferQueueProps> = ({
  transfers,
  onCancel,
}) => {
  const { t } = useLanguage();

  return (
    <section className="surface-card p-4">
      <div className="mb-3 flex items-center justify-between">
        <div className="flex items-center gap-2">
          <h3 className="text-sm font-semibold">{t.files.queueTitle}</h3>
          <span
            className="rounded-md px-2 py-0.5 text-[11px] font-medium"
            style={{
              backgroundColor: "var(--bg-surface-muted)",
              color: "var(--text-muted)",
            }}
          >
            {t.files.chunkTelemetry}
          </span>
        </div>
      </div>

      {transfers.length === 0 ? (
        <div className="text-xs" style={{ color: "var(--text-muted)" }}>
          {t.files.dropHint}
        </div>
      ) : (
        <div className="flex flex-col gap-2">
          {transfers.map((item) => {
            const pct =
              item.totalBytes > 0
                ? Math.min(100, Math.round((item.bytesDone / item.totalBytes) * 100))
                : item.status === "completed"
                  ? 100
                  : 0;
            const active =
              item.status === "queued" || item.status === "in_progress";

            return (
              <div
                key={item.transferId}
                className="rounded-xl p-3 border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-center justify-between gap-3">
                  <div className="flex items-center gap-2 min-w-0">
                    {item.direction === "upload" ? (
                      <ArrowUpRight size={15} style={{ color: "var(--accent)" }} />
                    ) : (
                      <ArrowDownLeft
                        size={15}
                        style={{ color: "var(--status-success)" }}
                      />
                    )}
                    <span className="truncate text-xs font-semibold">
                      {item.fileName}
                    </span>
                    {item.blake3Verified && (
                      <span
                        className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-medium"
                        style={{
                          backgroundColor: "var(--accent-soft)",
                          color: "var(--status-success)",
                        }}
                      >
                        <ShieldCheck size={11} />
                        {t.files.blake3Verified}
                      </span>
                    )}
                  </div>

                  <div className="flex items-center gap-3 shrink-0">
                    <span
                      className="font-mono-tabular text-[11px]"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {formatBytes(item.bytesDone)} / {formatBytes(item.totalBytes)}
                      {item.speedBps > 0 ? ` · ${formatBytes(item.speedBps)}/s` : ""}
                    </span>
                    <span className="text-[11px] font-medium">
                      {t.files.status[item.status]}
                    </span>
                    {active ? (
                      <button
                        type="button"
                        onClick={() => onCancel(item.transferId)}
                        className="rounded-lg p-1 cursor-pointer"
                        style={{ color: "var(--status-danger)" }}
                        title={t.common.cancel}
                      >
                        <X size={14} />
                      </button>
                    ) : item.status === "completed" ? (
                      <CheckCircle2
                        size={14}
                        style={{ color: "var(--status-success)" }}
                      />
                    ) : null}
                  </div>
                </div>

                <div
                  className="mt-2 h-1.5 w-full overflow-hidden rounded-full"
                  style={{ backgroundColor: "var(--border-subtle)" }}
                >
                  <div
                    className="h-full rounded-full"
                    style={{
                      width: `${pct}%`,
                      backgroundColor:
                        item.status === "failed" || item.status === "cancelled"
                          ? "var(--status-danger)"
                          : "var(--accent)",
                    }}
                  />
                </div>
                {item.error && (
                  <div
                    className="mt-1 text-[11px]"
                    style={{ color: "var(--status-danger)" }}
                  >
                    {item.error}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
};
