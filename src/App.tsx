import React, { useEffect, useState } from "react";
import { AppShell } from "./components/layout/AppShell";
import { LanguageProvider, useLanguage } from "./i18n/LanguageContext";
import { AppearancePage } from "./pages/AppearancePage";
import { HomePage } from "./pages/HomePage";
import { redeskApi } from "./services/bridge";
import { ThemeProvider } from "./theme/ThemeContext";
import type {
  AppPage,
  DeviceIdentity,
  FavoriteDevice,
  LanPeer,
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

const ReDeskRoot: React.FC = () => {
  const { t } = useLanguage();
  const [activePage, setActivePage] = useState<AppPage>("home");
  const [device, setDevice] = useState<DeviceIdentity>(INITIAL_DEVICE);
  const [favorites, setFavorites] = useState<FavoriteDevice[]>([]);
  const [lanPeers, setLanPeers] = useState<LanPeer[]>([]);
  const [session] = useState<SessionTelemetry | null>(null);

  useEffect(() => {
    void redeskApi.getDeviceInfo().then(setDevice).catch(() => {});
    void redeskApi.listFavorites().then(setFavorites).catch(() => {});
    void redeskApi.listLanPeers().then(setLanPeers).catch(() => {});
  }, []);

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
          onRefreshPairing={() => {
            void redeskApi.refreshPairingCode().then(setDevice).catch(() => {});
          }}
        />
      )}
      {activePage === "appearance" && <AppearancePage />}
      {(activePage === "session" ||
        activePage === "files" ||
        activePage === "settings") && (
        <div className="surface-card p-6">
          <h2 className="text-base font-semibold">{t.nav[activePage]}</h2>
          <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
            {t.session.noActiveSessionHint}
          </p>
        </div>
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
