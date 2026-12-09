export type ThemeMode = "light" | "dark" | "system";

export type PaletteId =
  | "arctic-blue"
  | "graphite-mono"
  | "emerald-mint"
  | "sunset-coral"
  | "royal-violet"
  | "amber-gold"
  | "rose-quartz"
  | "ocean-teal"
  | "crimson-ruby"
  | "indigo-night";

export type SurfaceMaterial = "original" | "liquid-glass";

export type Language = "en" | "th";

export type PermissionTier =
  | "full_access"
  | "control_only"
  | "view_and_file_only"
  | "view_only";

export type FpsMode = "fps15" | "fps30" | "fps60" | "match_monitor_hz";

export type ResolutionScale = "scale100" | "scale75" | "scale50";

export type QualityPreset = "data_saver" | "balanced" | "high" | "ultra";

export type EncoderBackend =
  | "nvenc"
  | "quick_sync"
  | "amf"
  | "media_foundation_sw"
  | "dirty_tiles";

export interface CustomThemeConfig {
  primaryAccent: string;
  surfaceTint: string;
  borderContrast: number; // 0.06 to 0.40
}

export interface AppearanceSettings {
  themeMode: ThemeMode;
  paletteId: PaletteId | "custom";
  customTheme: CustomThemeConfig;
  surfaceMaterial: SurfaceMaterial;
  enableAnimations: boolean;
  language: Language;
}

export interface StartupConfig {
  enabled: boolean;
  startMinimized: boolean;
}

export interface AppSettings {
  appearance: AppearanceSettings;
  startup: StartupConfig;
  minimizeToTrayOnClose: boolean;
  acceptIncoming: boolean;
  quicPort: number;
  enableMdns: boolean;
  defaultPermissionTier: PermissionTier;
  stunServers: string[];
}

export interface DeviceIdentity {
  peerId: string;
  displayName: string;
  fingerprint: string;
  publicKeyBase64: string;
  quicPort: number;
  lanAddresses: string[];
  publicEndpoint: string | null;
  pairingCode: string;
  hasAccessPin: boolean;
  acceptIncoming: boolean;
}

export interface FavoriteDevice {
  id: string;
  peerId: string;
  alias: string;
  tag: string;
  hostAddress: string;
  port: number;
  pairingCode: string | null;
  permissionTier: PermissionTier;
  savedPin: string | null;
  isOnlineLan: boolean;
  lastSeenAt: string | null;
  createdAt: string;
}

export interface LanPeer {
  peerId: string;
  displayName: string;
  fingerprint: string;
  addresses: string[];
  port: number;
  discoveredAt: string;
}

export interface TrustedDevice {
  peerId: string;
  displayName: string;
  fingerprint: string;
  permissionTier: PermissionTier;
  rememberPermission: boolean;
  grantedAt: string;
  lastConnectedAt: string | null;
}

export interface SessionHistoryEntry {
  id: string;
  peerId: string;
  peerName: string;
  direction: "outgoing" | "incoming";
  endpoint: string;
  permissionTier: PermissionTier;
  startedAt: string;
  endedAt: string | null;
  bytesTransferred: number;
  status: string;
}

export interface MonitorInfo {
  index: number;
  name: string;
  width: number;
  height: number;
  refreshRateHz: number;
  originX: number;
  originY: number;
  isPrimary: boolean;
}

export interface StreamQualityConfig {
  fpsMode: FpsMode;
  resolutionScale: ResolutionScale;
  qualityPreset: QualityPreset;
  monitorIndex: number;
}

export interface SessionTelemetry {
  sessionId: string;
  role: "viewer" | "host";
  peerId: string;
  peerName: string;
  endpoint: string;
  permissionTier: PermissionTier;
  monitor: MonitorInfo;
  quality: StreamQualityConfig;
  encoderBackend: EncoderBackend;
  actualFps: number;
  rttMs: number;
  bitrateKbps: number;
}

export interface IncomingConnectionRequest {
  requestId: string;
  peerId: string;
  displayName: string;
  fingerprint: string;
  remoteAddress: string;
  isLan: boolean;
  requestedTier: PermissionTier;
  pinVerified: boolean;
  timeoutSeconds: number;
}

export interface DriveInfo {
  letter: string;
  label: string;
  driveType: string;
  totalBytes: number;
  freeBytes: number;
}

export interface FileEntry {
  name: string;
  path: string;
  isDir: boolean;
  sizeBytes: number;
  modifiedAt: string;
}

export interface FileTransferProgress {
  transferId: string;
  fileName: string;
  sourcePath: string;
  destinationPath: string;
  direction: "upload" | "download";
  bytesDone: number;
  totalBytes: number;
  speedBps: number;
  status: "queued" | "in_progress" | "completed" | "failed" | "cancelled";
  blake3Verified: boolean;
  error: string | null;
}

export type AppPage = "home" | "session" | "files" | "appearance" | "settings";
