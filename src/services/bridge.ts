import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  DeviceIdentity,
  DriveInfo,
  FavoriteDevice,
  FileEntry,
  FileTransferProgress,
  IncomingConnectionRequest,
  LanPeer,
  MonitorInfo,
  PermissionTier,
  SessionHistoryEntry,
  SessionTelemetry,
  StartupConfig,
  StreamQualityConfig,
  TrustedDevice,
} from "../types/redesk";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

async function safeInvoke<T>(
  cmd: string,
  args?: Record<string, unknown>,
  fallback?: () => T,
): Promise<T> {
  if (!isTauriRuntime()) {
    if (fallback) return fallback();
    throw new Error(`Tauri command ${cmd} unavailable outside desktop runtime`);
  }
  return invoke<T>(cmd, args);
}

const previewDevice: DeviceIdentity = {
  peerId: "rdk-local-preview-01",
  displayName: "WORKSTATION-WIN11",
  fingerprint: "7E9B-4C12-A8F0-39D1",
  publicKeyBase64: "preview-ed25519-pubkey",
  quicPort: 21118,
  lanAddresses: ["192.168.1.42"],
  publicEndpoint: null,
  pairingCode: "RDK1-PREVIEW-STUN-LOCAL",
  hasAccessPin: false,
  acceptIncoming: true,
};

const previewSettings: AppSettings = {
  appearance: {
    themeMode: "system",
    paletteId: "arctic-blue",
    customTheme: {
      primaryAccent: "#0067c0",
      surfaceTint: "#dbeafe",
      borderContrast: 0.12,
    },
    surfaceMaterial: "original",
    enableAnimations: true,
    language: "en",
  },
  startup: {
    enabled: false,
    startMinimized: false,
  },
  minimizeToTrayOnClose: true,
  acceptIncoming: true,
  quicPort: 21118,
  enableMdns: true,
  defaultPermissionTier: "full_access",
  stunServers: ["stun.l.google.com:19302", "stun1.l.google.com:19302"],
};

export const redeskApi = {
  getDeviceInfo: () =>
    safeInvoke<DeviceIdentity>("get_device_info", undefined, () => previewDevice),
  refreshPairingCode: () =>
    safeInvoke<DeviceIdentity>("refresh_pairing_code", undefined, () => previewDevice),
  setAccessPin: (pin: string | null) =>
    safeInvoke<DeviceIdentity>("set_access_pin", { pin }, () => ({
      ...previewDevice,
      hasAccessPin: Boolean(pin),
    })),
  setAcceptIncoming: (accept: boolean) =>
    safeInvoke<void>("set_accept_incoming", { accept }, () => undefined),

  listFavorites: () =>
    safeInvoke<FavoriteDevice[]>("list_favorites", undefined, () => []),
  pinFavorite: (payload: {
    peerId: string;
    alias: string;
    tag: string;
    hostAddress: string;
    port: number;
    pairingCode: string | null;
    permissionTier: PermissionTier;
    savedPin: string | null;
  }) =>
    safeInvoke<FavoriteDevice>("pin_favorite", { payload }, () => ({
      id: crypto.randomUUID(),
      ...payload,
      isOnlineLan: false,
      lastSeenAt: null,
      createdAt: new Date().toISOString(),
    })),
  updateFavorite: (payload: {
    id: string;
    alias: string;
    tag: string;
    hostAddress: string;
    port: number;
    pairingCode: string | null;
    permissionTier: PermissionTier;
    savedPin: string | null;
  }) =>
    safeInvoke<FavoriteDevice>("update_favorite", { payload }, () => ({
      ...payload,
      peerId: payload.id,
      isOnlineLan: false,
      lastSeenAt: null,
      createdAt: new Date().toISOString(),
    })),
  unpinFavorite: (id: string) =>
    safeInvoke<void>("unpin_favorite", { id }, () => undefined),

  listLanPeers: () =>
    safeInvoke<LanPeer[]>("list_lan_peers", undefined, () => []),
  listTrustedDevices: () =>
    safeInvoke<TrustedDevice[]>("list_trusted_devices", undefined, () => []),
  updateTrustedDeviceTier: (peerId: string, permissionTier: PermissionTier) =>
    safeInvoke<void>(
      "update_trusted_device_tier",
      { peerId, permissionTier },
      () => undefined,
    ),
  revokeTrustedDevice: (peerId: string) =>
    safeInvoke<void>("revoke_trusted_device", { peerId }, () => undefined),
  listSessionHistory: () =>
    safeInvoke<SessionHistoryEntry[]>("list_session_history", undefined, () => []),
  clearSessionHistory: () =>
    safeInvoke<void>("clear_session_history", undefined, () => undefined),

  getSettings: () =>
    safeInvoke<AppSettings>("get_settings", undefined, () => previewSettings),
  saveSettings: (settings: AppSettings) =>
    safeInvoke<void>("save_settings", { settings }, () => undefined),
  getStartupStatus: () =>
    safeInvoke<StartupConfig>("get_startup_status", undefined, () => ({
      enabled: false,
      startMinimized: false,
    })),
  setStartupStatus: (enabled: boolean, startMinimized: boolean) =>
    safeInvoke<StartupConfig>(
      "set_startup_status",
      { enabled, startMinimized },
      () => ({ enabled, startMinimized }),
    ),

  connectPeer: (target: string, pin: string | null, mode: "desktop" | "files") =>
    safeInvoke<SessionTelemetry>("connect_peer", { target, pin, mode }),
  disconnectSession: () =>
    safeInvoke<void>("disconnect_session", undefined, () => undefined),
  getActiveSession: () =>
    safeInvoke<SessionTelemetry | null>("get_active_session", undefined, () => null),
  respondIncomingRequest: (
    requestId: string,
    accepted: boolean,
    permissionTier: PermissionTier,
    rememberDevice: boolean,
  ) =>
    safeInvoke<void>(
      "respond_incoming_request",
      { requestId, accepted, permissionTier, rememberDevice },
      () => undefined,
    ),

  listHostMonitors: () =>
    safeInvoke<MonitorInfo[]>("list_host_monitors", undefined, () => []),
  updateStreamQuality: (quality: StreamQualityConfig) =>
    safeInvoke<void>("update_stream_quality", { quality }, () => undefined),
  sendRemoteInput: (input: Record<string, unknown>) =>
    safeInvoke<void>("send_remote_input", { input }, () => undefined),
  subscribeVideoFrames: async (
    onPacket: (bytes: Uint8Array) => void,
  ): Promise<void> => {
    if (!isTauriRuntime()) return;
    const channel = new Channel<number[] | Uint8Array | ArrayBuffer>();
    channel.onmessage = (payload) => {
      if (payload instanceof Uint8Array) {
        onPacket(payload);
      } else if (payload instanceof ArrayBuffer) {
        onPacket(new Uint8Array(payload));
      } else if (Array.isArray(payload)) {
        onPacket(new Uint8Array(payload));
      }
    };
    await invoke("subscribe_video_frames", { channel });
  },

  localListDrives: () =>
    safeInvoke<DriveInfo[]>("local_list_drives", undefined, () => []),
  localListDir: (path: string) =>
    safeInvoke<FileEntry[]>("local_list_dir", { path }, () => []),
  localCreateDir: (path: string) =>
    safeInvoke<void>("local_create_dir", { path }, () => undefined),
  remoteListDrives: () =>
    safeInvoke<DriveInfo[]>("remote_list_drives", undefined, () => []),
  remoteListDir: (path: string) =>
    safeInvoke<FileEntry[]>("remote_list_dir", { path }, () => []),
  remoteCreateDir: (path: string) =>
    safeInvoke<void>("remote_create_dir", { path }, () => undefined),
  startFileUpload: (localPath: string, remoteDir: string) =>
    safeInvoke<string>("start_file_upload", { localPath, remoteDir }),
  startFileDownload: (remotePath: string, localDir: string) =>
    safeInvoke<string>("start_file_download", { remotePath, localDir }),
  cancelFileTransfer: (transferId: string) =>
    safeInvoke<void>("cancel_file_transfer", { transferId }, () => undefined),

  onIncomingRequest: async (
    handler: (req: IncomingConnectionRequest) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return () => {};
    return listen<IncomingConnectionRequest>("incoming-connection-request", (e) =>
      handler(e.payload),
    );
  },
  onLanPeersUpdated: async (
    handler: (peers: LanPeer[]) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return () => {};
    return listen<LanPeer[]>("lan-peers-updated", (e) => handler(e.payload));
  },
  onFileTransferProgress: async (
    handler: (progress: FileTransferProgress) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return () => {};
    return listen<FileTransferProgress>("file-transfer-progress", (e) =>
      handler(e.payload),
    );
  },
  onSessionTelemetry: async (
    handler: (telemetry: SessionTelemetry | null) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return () => {};
    return listen<SessionTelemetry | null>("session-telemetry", (e) =>
      handler(e.payload),
    );
  },
  onRemoteCursorShape: async (
    handler: (cursor: string) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return () => {};
    return listen<string>("remote-cursor-shape", (e) => handler(e.payload));
  },
};
