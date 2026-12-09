import React, { useEffect, useRef, useState } from "react";
import { Eye, Monitor } from "lucide-react";
import { FloatingHud } from "../components/session/FloatingHud";
import { useLanguage } from "../i18n/LanguageContext";
import { redeskApi } from "../services/bridge";
import type {
  MonitorInfo,
  SessionTelemetry,
  StreamQualityConfig,
} from "../types/redesk";

interface SessionPageProps {
  session: SessionTelemetry | null;
  onGoHome: () => void;
  onOpenFiles: () => void;
  onDisconnect: () => void;
}

interface ParsedVideoHeader {
  width: number;
  height: number;
  codec: string;
}

async function drawJpegTiles(
  ctx: CanvasRenderingContext2D,
  canvas: HTMLCanvasElement,
  header: ParsedVideoHeader,
  payload: Uint8Array,
) {
  if (canvas.width !== header.width || canvas.height !== header.height) {
    canvas.width = header.width;
    canvas.height = header.height;
  }
  const view = new DataView(
    payload.buffer,
    payload.byteOffset,
    payload.byteLength,
  );
  const tileCount = view.getUint16(4, true);
  let offset = 6;
  const jobs: Promise<{
    x: number;
    y: number;
    w: number;
    h: number;
    bitmap: ImageBitmap;
  } | null>[] = [];

  for (let i = 0; i < tileCount && offset + 12 <= payload.length; i++) {
    const x = view.getUint16(offset, true);
    const y = view.getUint16(offset + 2, true);
    const w = view.getUint16(offset + 4, true);
    const h = view.getUint16(offset + 6, true);
    const jpgLen = view.getUint32(offset + 8, true);
    offset += 12;
    if (offset + jpgLen > payload.length || w === 0 || h === 0 || jpgLen === 0) {
      break;
    }
    const slice = new Uint8Array(payload.subarray(offset, offset + jpgLen));
    offset += jpgLen;
    const blob = new Blob([slice], { type: "image/jpeg" });
    jobs.push(
      createImageBitmap(blob)
        .then((bitmap) => ({ x, y, w, h, bitmap }))
        .catch(() => null),
    );
  }

  const decoded = await Promise.all(jobs);
  for (const tile of decoded) {
    if (!tile) continue;
    ctx.drawImage(tile.bitmap, tile.x, tile.y, tile.w, tile.h);
    tile.bitmap.close();
  }
}

function drawDirtyTiles(
  ctx: CanvasRenderingContext2D,
  canvas: HTMLCanvasElement,
  header: ParsedVideoHeader,
  payload: Uint8Array,
) {
  if (canvas.width !== header.width || canvas.height !== header.height) {
    canvas.width = header.width;
    canvas.height = header.height;
  }
  if (
    payload.length < 6 ||
    payload[0] !== 82 || // R
    payload[1] !== 68 || // D
    payload[2] !== 75 || // K
    payload[3] !== 84 // T
  ) {
    return;
  }
  const view = new DataView(
    payload.buffer,
    payload.byteOffset,
    payload.byteLength,
  );
  const tileCount = view.getUint16(4, true);
  let offset = 6;

  for (let i = 0; i < tileCount && offset + 8 <= payload.length; i++) {
    const x = view.getUint16(offset, true);
    const y = view.getUint16(offset + 2, true);
    const w = view.getUint16(offset + 4, true);
    const h = view.getUint16(offset + 6, true);
    offset += 8;

    const byteLen = w * h * 4;
    if (offset + byteLen > payload.length || w === 0 || h === 0) break;
    const rgba = new Uint8ClampedArray(payload.subarray(offset, offset + byteLen));
    const img = new ImageData(rgba, w, h);
    ctx.putImageData(img, x, y);
    offset += byteLen;
  }
}

export const SessionPage: React.FC<SessionPageProps> = ({
  session,
  onGoHome,
  onOpenFiles,
  onDisconnect,
}) => {
  const { t } = useLanguage();
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [remoteCursor, setRemoteCursor] = useState<string>("default");
  const lastMoveSent = useRef(0);

  const canControl =
    session?.permissionTier === "full_access" ||
    session?.permissionTier === "control_only";

  useEffect(() => {
    if (!session) return;
    setMonitors([session.monitor]);
    setRemoteCursor("default");
    void redeskApi.listHostMonitors().then((list) => {
      if (list.length > 0) setMonitors(list);
    });

    let unlistenCursor: (() => void) | null = null;
    void redeskApi
      .onRemoteCursorShape((cur) => setRemoteCursor(cur || "default"))
      .then((fn) => {
        unlistenCursor = fn;
      });

    let decodeChain = Promise.resolve();
    const decoder = new TextDecoder();

    void redeskApi.subscribeVideoFrames((packet) => {
      if (packet.length < 4) return;
      const view = new DataView(
        packet.buffer,
        packet.byteOffset,
        packet.byteLength,
      );
      const hdrLen = view.getUint32(0, true);
      if (4 + hdrLen > packet.length) return;
      const hdrStr = decoder.decode(packet.subarray(4, 4 + hdrLen));
      const hdr = JSON.parse(hdrStr) as ParsedVideoHeader;
      const payload = new Uint8Array(packet.subarray(4 + hdrLen));

      const canvas = canvasRef.current;
      const ctx = canvas?.getContext("2d");
      if (!canvas || !ctx) return;

      if (
        payload.length >= 6 &&
        payload[0] === 82 && // R
        payload[1] === 68 && // D
        payload[2] === 75 && // K
        payload[3] === 74 // J
      ) {
        decodeChain = decodeChain.then(() =>
          drawJpegTiles(ctx, canvas, hdr, payload),
        );
      } else {
        decodeChain = decodeChain.then(() => {
          drawDirtyTiles(ctx, canvas, hdr, payload);
        });
      }
    });

    return () => {
      unlistenCursor?.();
    };
  }, [session?.sessionId]);

  const sendNormalizedPointer = (clientX: number, clientY: number) => {
    if (!canControl || !canvasRef.current) return;
    const now = performance.now();
    if (now - lastMoveSent.current < 8) return;
    lastMoveSent.current = now;
    const rect = canvasRef.current.getBoundingClientRect();
    const x = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    const y = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));
    void redeskApi.sendRemoteInput({ kind: "mouse_move", x, y });
  };

  const mapMouseButton = (btn: number) => {
    switch (btn) {
      case 1:
        return "middle";
      case 2:
        return "right";
      case 3:
        return "x1";
      case 4:
        return "x2";
      default:
        return "left";
    }
  };

  const handleQualityChange = (next: StreamQualityConfig) => {
    void redeskApi.updateStreamQuality(next);
  };

  const handleToggleFullscreen = () => {
    if (!document.fullscreenElement) {
      void containerRef.current?.requestFullscreen?.();
    } else {
      void document.exitFullscreen?.();
    }
  };

  if (!session) {
    return (
      <div className="surface-card flex min-h-[460px] flex-col items-center justify-center p-8 text-center">
        <div
          className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl"
          style={{
            backgroundColor: "var(--accent-soft)",
            color: "var(--accent)",
          }}
        >
          <Monitor size={24} />
        </div>
        <h2 className="text-base font-semibold">
          {t.session.noActiveSession}
        </h2>
        <p className="mt-1 max-w-md text-xs" style={{ color: "var(--text-muted)" }}>
          {t.session.noActiveSessionHint}
        </p>
        <button
          type="button"
          onClick={onGoHome}
          className="mt-4 rounded-xl px-4 py-2 text-xs font-semibold cursor-pointer"
          style={{
            backgroundColor: "var(--accent)",
            color: "var(--accent-fg)",
          }}
        >
          {t.session.goHome}
        </button>
      </div>
    );
  }

  return (
    <div
      ref={containerRef}
      tabIndex={0}
      onKeyDown={(e) => {
        if (!canControl) return;
        e.preventDefault();
        void redeskApi.sendRemoteInput({
          kind: "key",
          virtual_key: e.keyCode || 0,
          scan_code: 0,
          pressed: true,
          extended: e.location === 3,
        });
      }}
      onKeyUp={(e) => {
        if (!canControl) return;
        e.preventDefault();
        void redeskApi.sendRemoteInput({
          kind: "key",
          virtual_key: e.keyCode || 0,
          scan_code: 0,
          pressed: false,
          extended: e.location === 3,
        });
      }}
      className="relative flex h-[calc(100vh-48px)] w-full flex-col items-center justify-center overflow-hidden rounded-2xl bg-black outline-none"
    >
      <FloatingHud
        session={session}
        monitors={monitors}
        onChangeQuality={handleQualityChange}
        onOpenFiles={onOpenFiles}
        onToggleFullscreen={handleToggleFullscreen}
        onDisconnect={onDisconnect}
      />

      {!canControl && (
        <div className="surface-card-elevated fixed bottom-4 left-1/2 z-30 flex -translate-x-1/2 items-center gap-2 px-3.5 py-1.5 text-xs font-medium">
          <Eye size={14} style={{ color: "var(--status-warning)" }} />
          {t.session.readOnlyNotice}
        </div>
      )}

      <canvas
        ref={canvasRef}
        width={session.monitor.width}
        height={session.monitor.height}
        onContextMenu={(e) => e.preventDefault()}
        onMouseMove={(e) => sendNormalizedPointer(e.clientX, e.clientY)}
        onMouseDown={(e) => {
          if (!canControl) return;
          sendNormalizedPointer(e.clientX, e.clientY);
          void redeskApi.sendRemoteInput({
            kind: "mouse_button",
            button: mapMouseButton(e.button),
            pressed: true,
          });
        }}
        onMouseUp={(e) => {
          if (!canControl) return;
          void redeskApi.sendRemoteInput({
            kind: "mouse_button",
            button: mapMouseButton(e.button),
            pressed: false,
          });
        }}
        onWheel={(e) => {
          if (!canControl) return;
          void redeskApi.sendRemoteInput({
            kind: "mouse_wheel",
            delta_x: Math.round(-e.deltaX),
            delta_y: Math.round(-e.deltaY),
          });
        }}
        style={{ cursor: canControl ? remoteCursor : "default" }}
        className="h-auto w-auto max-h-full max-w-full"
      />
    </div>
  );
};
