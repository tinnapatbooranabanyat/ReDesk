import React, { useCallback, useEffect, useRef, useState } from "react";
import { ApprovalModal } from "./components/approval/ApprovalModal";
import { AppShell } from "./components/layout/AppShell";
import { LanguageProvider, useLanguage } from "./i18n/LanguageContext";
import { AppearancePage } from "./pages/AppearancePage";
import { FileManagerPage } from "./pages/FileManagerPage";
import { HomePage } from "./pages/HomePage";
import { SessionPage } from "./pages/SessionPage";
import { SettingsPage } from "./pages/SettingsPage";
import { redeskApi } from "./services/bridge";
import { ThemeProvider, useTheme } from "./theme/ThemeContext";
import type {
  AppPage,
  AppSettings,
  DeviceIdentity,
  FavoriteDevice,
  FileTransferProgress,
  IncomingConnectionRequest,
  LanPeer,
  PermissionTier,
  SessionTelemetry,
} from "./types/redesk";

const INITIAL_DEVICE: DeviceIdentity = {
  peerId: "rdk-local-01",
  displayName: "WINDOWS11-HOST",
  fingerprint: "0000-0000-0000-0000",
  publicKeyBase64: "",
  quicPort: 21118,
  lanAddresses: ["127.0.0.1"],
  publicEndpoint: null,
  pairingCode: "RDK1-INITIALIZING",
  hasAccessPin: false,
  acceptIncoming: true,
};

const DEFAULT_SETTINGS: AppSettings = {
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
  stunServers: [
    "stun.l.google.com:19302",
    "stun1.l.google.com:19302",
    "stun.cloudflare.com:3478",
  ],
};

const ReDeskRoot: React.FC = () => {
  const { language, setLanguage } = useLanguage();
  const {
    themeMode,
    paletteId,
    customTheme,
    surfaceMaterial,
    enableAnimations,
    applyAppearance,
  } = useTheme();

  const [activePage, setActivePage] = useState<AppPage>("home");
  const [device, setDevice] = useState<DeviceIdentity>(INITIAL_DEVICE);
  const [favorites, setFavorites] = useState<FavoriteDevice[]>([]);
  const [lanPeers, setLanPeers] = useState<LanPeer[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [session, setSession] = useState<SessionTelemetry | null>(null);
  const [connecting, setConnecting] = useState(false);
  const [connectError, setConnectError] = useState<string | null>(null);
  const [incomingRequest, setIncomingRequest] =
    useState<IncomingConnectionRequest | null>(null);
  const [transfers, setTransfers] = useState<FileTransferProgress[]>([]);
  const hydratedRef = useRef(false);

  const reloadHomeData = useCallback(() => {
    void redeskApi.getDeviceInfo().then(setDevice).catch(() => {});
    void redeskApi.listFavorites().then(setFavorites).catch(() => {});
    void redeskApi.listLanPeers().then(setLanPeers).catch(() => {});
  }, []);

  useEffect(() => {
    reloadHomeData();
    void redeskApi.getActiveSession().then(setSession).catch(() => {});
    void redeskApi
      .getSettings()
      .then((loaded) => {
        setSettings(loaded);
        applyAppearance(loaded.appearance);
        if (loaded.appearance.language === "th" || loaded.appearance.language === "en") {
          setLanguage(loaded.appearance.language);
        }
        hydratedRef.current = true;
      })
      .catch(() => {
        hydratedRef.current = true;
      });
  }, [reloadHomeData, applyAppearance, setLanguage]);

  // Persist appearance & language changes automatically into encrypted SQLite vault
  useEffect(() => {
    if (!hydratedRef.current) return;
    const next: AppSettings = {
      ...settings,
      appearance: {
        themeMode,
        paletteId,
        customTheme,
        surfaceMaterial,
        enableAnimations,
        language,
      },
    };
    setSettings(next);
    void redeskApi.saveSettings(next).catch(() => {});
  }, [themeMode, paletteId, customTheme, surfaceMaterial, enableAnimations, language]);

  // Subscribe to backend events
  useEffect(() => {
    const cleanups: (() => void)[] = [];

    void redeskApi
      .onIncomingRequest((req) => setIncomingRequest(req))
      .then((fn) => cleanups.push(fn));

    void redeskApi
      .onLanPeersUpdated((peers) => {
        setLanPeers(peers);
        void redeskApi.listFavorites().then(setFavorites).catch(() => {});
      })
      .then((fn) => cleanups.push(fn));

    void redeskApi
      .onSessionTelemetry((telemetry) => setSession(telemetry))
      .then((fn) => cleanups.push(fn));

    void redeskApi
      .onFileTransferProgress((progress) => {
        setTransfers((prev) => {
          const exists = prev.some((p) => p.transferId === progress.transferId);
          if (exists) {
            return prev.map((p) =>
              p.transferId === progress.transferId ? progress : p,
            );
          }
          return [progress, ...prev];
        });
      })
      .then((fn) => cleanups.push(fn));

    return () => {
      for (const unlisten of cleanups) unlisten();
    };
  }, []);

  const handleConnect = async (
    target: string,
    pin: string | null,
    mode: "desktop" | "files",
  ) => {
    setConnecting(true);
    setConnectError(null);
    try {
      const telemetry = await redeskApi.connectPeer(target, pin, mode);
      setSession(telemetry);
      setActivePage(mode === "files" ? "files" : "session");
      void redeskApi.listFavorites().then(setFavorites).catch(() => {});
    } catch (err) {
      setConnectError(err instanceof Error ? err.message : String(err));
    } finally {
      setConnecting(false);
    }
  };

  const handleDisconnect = async () => {
    await redeskApi.disconnectSession();
    setSession(null);
    setActivePage("home");
  };

  const handlePinFavorite = async (data: {
    id?: string;
    peerId: string;
    alias: string;
    tag: string;
    hostAddress: string;
    port: number;
    pairingCode: string | null;
    permissionTier: PermissionTier;
    savedPin: string | null;
  }) => {
    if (data.id) {
      await redeskApi.updateFavorite({
        id: data.id,
        alias: data.alias,
        tag: data.tag,
        hostAddress: data.hostAddress,
        port: data.port,
        pairingCode: data.pairingCode,
        permissionTier: data.permissionTier,
        savedPin: data.savedPin,
      });
    } else {
      await redeskApi.pinFavorite(data);
    }
    const updated = await redeskApi.listFavorites();
    setFavorites(updated);
  };

  const handleUnpinFavorite = async (id: string) => {
    await redeskApi.unpinFavorite(id);
    const updated = await redeskApi.listFavorites();
    setFavorites(updated);
  };

  return (
    <AppShell
      activePage={activePage}
      onNavigate={setActivePage}
      hasActiveSession={Boolean(session)}
    >
      {activePage === "home" && (
        <HomePage
          device={device}
          favorites={favorites}
          lanPeers={lanPeers}
          connecting={connecting}
          connectError={connectError}
          onRefreshPairing={() => {
            void redeskApi.refreshPairingCode().then(setDevice).catch(() => {});
          }}
          onToggleAcceptIncoming={(accept) => {
            void redeskApi.setAcceptIncoming(accept).then(() => {
              setDevice((prev) => ({ ...prev, acceptIncoming: accept }));
            });
          }}
          onConnectTarget={(target, pin, mode) =>
            void handleConnect(target, pin, mode)
          }
          onPinFavorite={(data) => void handlePinFavorite(data)}
          onUnpinFavorite={(id) => void handleUnpinFavorite(id)}
        />
      )}

      {activePage === "session" && (
        <SessionPage
          session={session}
          onGoHome={() => setActivePage("home")}
          onOpenFiles={() => setActivePage("files")}
          onDisconnect={() => void handleDisconnect()}
        />
      )}

      {activePage === "files" && (
        <FileManagerPage
          session={session}
          transfers={transfers}
          onCancelTransfer={(tid) => void redeskApi.cancelFileTransfer(tid)}
        />
      )}

      {activePage === "appearance" && <AppearancePage />}

      {activePage === "settings" && (
        <SettingsPage
          settings={settings}
          onSaveSettings={async (next) => {
            setSettings(next);
            await redeskApi.saveSettings(next);
          }}
          onPinUpdated={reloadHomeData}
        />
      )}

      {incomingRequest && (
        <ApprovalModal
          request={incomingRequest}
          onRespond={(requestId, accepted, permissionTier, rememberDevice) => {
            setIncomingRequest(null);
            void redeskApi.respondIncomingRequest(
              requestId,
              accepted,
              permissionTier,
              rememberDevice,
            );
          }}
        />
      )}
    </AppShell>
  );
};

export const App: React.FC = () => {
  return (
    <LanguageProvider>
      <ThemeProvider>
        <ReDeskRoot />
      </ThemeProvider>
    </LanguageProvider>
  );
};

export default App;
