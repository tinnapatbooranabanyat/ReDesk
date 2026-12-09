import React, { useCallback, useEffect, useState } from "react";
import { ArrowDownLeft, ArrowUpRight } from "lucide-react";
import { FilePane } from "../components/files/FilePane";
import { TransferQueue } from "../components/files/TransferQueue";
import { useLanguage } from "../i18n/LanguageContext";
import { redeskApi } from "../services/bridge";
import type {
  DriveInfo,
  FileEntry,
  FileTransferProgress,
  SessionTelemetry,
} from "../types/redesk";

interface FileManagerPageProps {
  session: SessionTelemetry | null;
  transfers: FileTransferProgress[];
  onCancelTransfer: (transferId: string) => void;
}

export const FileManagerPage: React.FC<FileManagerPageProps> = ({
  session,
  transfers,
  onCancelTransfer,
}) => {
  const { t } = useLanguage();

  const [localDrives, setLocalDrives] = useState<DriveInfo[]>([]);
  const [localPath, setLocalPath] = useState("C:\\");
  const [localEntries, setLocalEntries] = useState<FileEntry[]>([]);
  const [localSelected, setLocalSelected] = useState<string[]>([]);
  const [localLoading, setLocalLoading] = useState(false);

  const [remoteDrives, setRemoteDrives] = useState<DriveInfo[]>([]);
  const [remotePath, setRemotePath] = useState("C:\\");
  const [remoteEntries, setRemoteEntries] = useState<FileEntry[]>([]);
  const [remoteSelected, setRemoteSelected] = useState<string[]>([]);
  const [remoteLoading, setRemoteLoading] = useState(false);

  const canTransferRemote =
    session &&
    (session.permissionTier === "full_access" ||
      session.permissionTier === "view_and_file_only");

  const remoteDisabledReason = !session
    ? t.files.remoteDisconnected
    : !canTransferRemote
      ? t.files.permissionBlocked
      : null;

  const loadLocalDir = useCallback(async (dir: string) => {
    setLocalLoading(true);
    try {
      const list = await redeskApi.localListDir(dir);
      setLocalPath(dir);
      setLocalEntries(list);
      setLocalSelected([]);
    } catch {
      // Keep previous path on error
    } finally {
      setLocalLoading(false);
    }
  }, []);

  const loadRemoteDir = useCallback(async (dir: string) => {
    if (!canTransferRemote) return;
    setRemoteLoading(true);
    try {
      const list = await redeskApi.remoteListDir(dir);
      setRemotePath(dir);
      setRemoteEntries(list);
      setRemoteSelected([]);
    } catch {
      // Keep previous path on error
    } finally {
      setRemoteLoading(false);
    }
  }, [canTransferRemote]);

  useEffect(() => {
    void redeskApi.localListDrives().then((drives) => {
      setLocalDrives(drives);
      const initial = drives[0]?.letter ?? "C:\\";
      void loadLocalDir(initial);
    });
  }, [loadLocalDir]);

  useEffect(() => {
    if (!canTransferRemote) {
      setRemoteDrives([]);
      setRemoteEntries([]);
      return;
    }
    void redeskApi.remoteListDrives().then((drives) => {
      setRemoteDrives(drives);
      const initial = drives[0]?.letter ?? "C:\\";
      void loadRemoteDir(initial);
    });
  }, [canTransferRemote, loadRemoteDir]);

  const toggleSelection = (
    setter: React.Dispatch<React.SetStateAction<string[]>>,
    path: string,
  ) => {
    setter((prev) =>
      prev.includes(path) ? prev.filter((p) => p !== path) : [...prev, path],
    );
  };

  const uploadPaths = async (paths: string[]) => {
    if (!canTransferRemote) return;
    for (const p of paths) {
      await redeskApi.startFileUpload(p, remotePath);
    }
  };

  const downloadPaths = async (paths: string[]) => {
    if (!canTransferRemote) return;
    for (const p of paths) {
      await redeskApi.startFileDownload(p, localPath);
    }
  };

  const joinPath = (base: string, folder: string) => {
    const clean = base.replace(/[\\/]+$/, "");
    return `${clean}\\${folder}`;
  };

  return (
    <div className="flex flex-col gap-5">
      <header>
        <h1 className="text-xl font-semibold tracking-tight">{t.files.title}</h1>
        <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
          {t.files.subtitle}
        </p>
      </header>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <FilePane
          side="local"
          title={t.files.localPaneTitle}
          drives={localDrives}
          currentPath={localPath}
          entries={localEntries}
          selectedPaths={localSelected}
          loading={localLoading}
          onNavigate={(p) => void loadLocalDir(p)}
          onRefresh={() => void loadLocalDir(localPath)}
          onCreateFolder={(name) => {
            const target = joinPath(localPath, name);
            void redeskApi
              .localCreateDir(target)
              .then(() => loadLocalDir(localPath));
          }}
          onToggleSelect={(p) => toggleSelection(setLocalSelected, p)}
          onDropFiles={(srcSide, paths) => {
            if (srcSide === "remote") void downloadPaths(paths);
          }}
          actionButton={
            <button
              type="button"
              disabled={!canTransferRemote || localSelected.length === 0}
              onClick={() => void uploadPaths(localSelected)}
              className="inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs font-medium cursor-pointer disabled:opacity-45"
              style={{
                backgroundColor: "var(--accent)",
                color: "var(--accent-fg)",
              }}
            >
              <ArrowUpRight size={13} />
              {t.files.sendToRemote}
            </button>
          }
        />

        <FilePane
          side="remote"
          title={
            session
              ? `${t.files.remotePaneTitle} · ${session.peerName}`
              : t.files.remotePaneTitle
          }
          disabledReason={remoteDisabledReason}
          drives={remoteDrives}
          currentPath={remotePath}
          entries={remoteEntries}
          selectedPaths={remoteSelected}
          loading={remoteLoading}
          onNavigate={(p) => void loadRemoteDir(p)}
          onRefresh={() => void loadRemoteDir(remotePath)}
          onCreateFolder={(name) => {
            const target = joinPath(remotePath, name);
            void redeskApi
              .remoteCreateDir(target)
              .then(() => loadRemoteDir(remotePath));
          }}
          onToggleSelect={(p) => toggleSelection(setRemoteSelected, p)}
          onDropFiles={(srcSide, paths) => {
            if (srcSide === "local") void uploadPaths(paths);
          }}
          actionButton={
            <button
              type="button"
              disabled={!canTransferRemote || remoteSelected.length === 0}
              onClick={() => void downloadPaths(remoteSelected)}
              className="surface-card inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs font-medium cursor-pointer disabled:opacity-45"
              style={{ color: "var(--text-primary)" }}
            >
              <ArrowDownLeft size={13} />
              {t.files.downloadToLocal}
            </button>
          }
        />
      </div>

      <TransferQueue transfers={transfers} onCancel={onCancelTransfer} />
    </div>
  );
};
