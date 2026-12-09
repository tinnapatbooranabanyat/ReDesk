import React, { useState } from "react";
import {
  ChevronDown,
  ChevronUp,
  FolderKanban,
  Maximize2,
  PhoneOff,
  SlidersHorizontal,
} from "lucide-react";
import { useLanguage } from "../../i18n/LanguageContext";
import type {
  FpsMode,
  MonitorInfo,
  QualityPreset,
  ResolutionScale,
  SessionTelemetry,
  StreamQualityConfig,
} from "../../types/redesk";

interface FloatingHudProps {
  session: SessionTelemetry;
  monitors: MonitorInfo[];
  onChangeQuality: (next: StreamQualityConfig) => void;
  onOpenFiles: () => void;
  onToggleFullscreen: () => void;
  onDisconnect: () => void;
}

const FPS_OPTIONS: FpsMode[] = ["fps15", "fps30", "fps60", "match_monitor_hz"];
const SCALE_OPTIONS: ResolutionScale[] = ["scale100", "scale75", "scale50"];
const QUALITY_OPTIONS: QualityPreset[] = [
  "data_saver",
  "balanced",
  "high",
  "ultra",
];

export const FloatingHud: React.FC<FloatingHudProps> = ({
  session,
  monitors,
  onChangeQuality,
  onOpenFiles,
  onToggleFullscreen,
  onDisconnect,
}) => {
  const { t } = useLanguage();
  const [collapsed, setCollapsed] = useState(false);

  const q = session.quality;
  const activeMonitor =
    monitors.find((m) => m.index === q.monitorIndex) ?? session.monitor;

  const update = (patch: Partial<StreamQualityConfig>) => {
    onChangeQuality({ ...q, ...patch });
  };

  if (collapsed) {
    return (
      <div className="surface-card-elevated fixed top-3 left-1/2 z-40 flex -translate-x-1/2 items-center gap-3 px-3.5 py-2 text-xs">
        <span className="font-semibold">{session.peerName}</span>
        <span className="font-mono-tabular" style={{ color: "var(--text-muted)" }}>
          {session.actualFps} FPS · {session.rttMs} ms · {activeMonitor.refreshRateHz}Hz
        </span>
        <button
          type="button"
          onClick={() => setCollapsed(false)}
          className="inline-flex items-center gap-1 rounded-lg px-2 py-1 font-medium cursor-pointer"
          style={{
            backgroundColor: "var(--accent-soft)",
            color: "var(--accent)",
          }}
        >
          <ChevronDown size={13} />
          {t.session.hudExpand}
        </button>
      </div>
    );
  }

  return (
    <div className="surface-card-elevated fixed top-3 left-1/2 z-40 flex w-[min(960px,calc(100vw-280px))] -translate-x-1/2 flex-wrap items-center justify-between gap-3 px-4 py-2.5 text-xs">
      {/* Left: Peer & Telemetry */}
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2">
          <span
            className="h-2 w-2 rounded-full"
            style={{ backgroundColor: "var(--status-success)" }}
          />
          <span className="font-semibold">{session.peerName}</span>
        </div>
        <div
          className="font-mono-tabular flex items-center gap-2 rounded-lg px-2.5 py-1 text-[11px]"
          style={{
            backgroundColor: "var(--bg-surface-muted)",
            color: "var(--text-secondary)",
          }}
        >
          <span>{session.actualFps} FPS</span>
          <span>·</span>
          <span>{session.rttMs} ms</span>
          <span>·</span>
          <span>{session.bitrateKbps} kbps</span>
          <span>·</span>
          <span>
            {t.session.hostRefreshRate}: {activeMonitor.refreshRateHz}Hz
          </span>
          <span>·</span>
          <span className="uppercase">{session.encoderBackend}</span>
        </div>
      </div>

      {/* Middle: Live FPS / Scale / Bitrate Controls */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="flex items-center gap-1">
          <SlidersHorizontal size={12} style={{ color: "var(--text-muted)" }} />
          <select
            aria-label={t.session.fpsLabel}
            value={q.fpsMode}
            onChange={(e) => update({ fpsMode: e.target.value as FpsMode })}
            className="rounded-lg px-2 py-1 text-xs outline-none border cursor-pointer"
            style={{
              backgroundColor: "var(--bg-surface-muted)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          >
            {FPS_OPTIONS.map((fps) => (
              <option key={fps} value={fps}>
                {fps === "match_monitor_hz"
                  ? `${t.session.fpsMatchHz} (${activeMonitor.refreshRateHz}Hz)`
                  : `${fps.replace("fps", "")} FPS`}
              </option>
            ))}
          </select>
        </div>

        <select
          aria-label={t.session.scaleLabel}
          value={q.resolutionScale}
          onChange={(e) =>
            update({ resolutionScale: e.target.value as ResolutionScale })
          }
          className="rounded-lg px-2 py-1 text-xs outline-none border cursor-pointer"
          style={{
            backgroundColor: "var(--bg-surface-muted)",
            borderColor: "var(--border-subtle)",
            color: "var(--text-primary)",
          }}
        >
          {SCALE_OPTIONS.map((sc) => (
            <option key={sc} value={sc}>
              {sc.replace("scale", "")}%
            </option>
          ))}
        </select>

        <select
          aria-label={t.session.qualityLabel}
          value={q.qualityPreset}
          onChange={(e) =>
            update({ qualityPreset: e.target.value as QualityPreset })
          }
          className="rounded-lg px-2 py-1 text-xs outline-none border cursor-pointer"
          style={{
            backgroundColor: "var(--bg-surface-muted)",
            borderColor: "var(--border-subtle)",
            color: "var(--text-primary)",
          }}
        >
          {QUALITY_OPTIONS.map((preset) => (
            <option key={preset} value={preset}>
              {t.session.qualityPresets[preset]}
            </option>
          ))}
        </select>

        {monitors.length > 1 && (
          <select
            aria-label={t.session.monitorLabel}
            value={q.monitorIndex}
            onChange={(e) =>
              update({ monitorIndex: Number.parseInt(e.target.value, 10) })
            }
            className="rounded-lg px-2 py-1 text-xs outline-none border cursor-pointer"
            style={{
              backgroundColor: "var(--bg-surface-muted)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          >
            {monitors.map((m) => (
              <option key={m.index} value={m.index}>
                #{m.index + 1} ({m.width}x{m.height} · {m.refreshRateHz}Hz)
              </option>
            ))}
          </select>
        )}
      </div>

      {/* Right: Files / Fullscreen / Collapse / Disconnect */}
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={onOpenFiles}
          className="surface-card inline-flex items-center gap-1 rounded-lg px-2.5 py-1 font-medium cursor-pointer"
        >
          <FolderKanban size={13} />
          {t.session.openFiles}
        </button>

        <button
          type="button"
          onClick={onToggleFullscreen}
          title={t.session.fullscreen}
          className="surface-card rounded-lg p-1.5 cursor-pointer"
        >
          <Maximize2 size={13} />
        </button>

        <button
          type="button"
          onClick={() => setCollapsed(true)}
          title={t.session.hudCollapse}
          className="surface-card rounded-lg p-1.5 cursor-pointer"
        >
          <ChevronUp size={13} />
        </button>

        <button
          type="button"
          onClick={onDisconnect}
          className="inline-flex items-center gap-1 rounded-lg px-2.5 py-1 font-semibold cursor-pointer"
          style={{
            backgroundColor: "var(--status-danger)",
            color: "#ffffff",
          }}
        >
          <PhoneOff size={13} />
          {t.common.disconnect}
        </button>
      </div>
    </div>
  );
};
