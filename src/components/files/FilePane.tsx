import React, { useState } from "react";
import {
  ArrowUp,
  File,
  Folder,
  FolderPlus,
  HardDrive,
  RefreshCw,
} from "lucide-react";
import { useLanguage } from "../../i18n/LanguageContext";
import type { DriveInfo, FileEntry } from "../../types/redesk";

interface FilePaneProps {
  side: "local" | "remote";
  title: string;
  disabledReason?: string | null;
  drives: DriveInfo[];
  currentPath: string;
  entries: FileEntry[];
  selectedPaths: string[];
  loading: boolean;
  onNavigate: (path: string) => void;
  onRefresh: () => void;
  onCreateFolder: (folderName: string) => void;
  onToggleSelect: (path: string) => void;
  onDropFiles: (sourceSide: "local" | "remote", paths: string[]) => void;
  actionButton?: React.ReactNode;
}

export function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const idx = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
  const val = bytes / 1024 ** idx;
  return `${val >= 100 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}

export const FilePane: React.FC<FilePaneProps> = ({
  side,
  title,
  disabledReason,
  drives,
  currentPath,
  entries,
  selectedPaths,
  loading,
  onNavigate,
  onRefresh,
  onCreateFolder,
  onToggleSelect,
  onDropFiles,
  actionButton,
}) => {
  const { t } = useLanguage();
  const [pathDraft, setPathDraft] = useState(currentPath);
  const [newFolderOpen, setNewFolderOpen] = useState(false);
  const [newFolderName, setNewFolderName] = useState("");
  const [dragOver, setDragOver] = useState(false);

  React.useEffect(() => {
    setPathDraft(currentPath);
  }, [currentPath]);

  const goUp = () => {
    const clean = currentPath.replace(/[\\/]+$/, "");
    const idx = Math.max(clean.lastIndexOf("\\"), clean.lastIndexOf("/"));
    if (idx <= 2) {
      if (clean.length >= 2 && clean[1] === ":") {
        onNavigate(clean.slice(0, 2) + "\\");
      }
      return;
    }
    onNavigate(clean.slice(0, idx));
  };

  const handleDragStart = (e: React.DragEvent, entry: FileEntry) => {
    if (entry.isDir) return;
    const paths = selectedPaths.includes(entry.path)
      ? selectedPaths
      : [entry.path];
    e.dataTransfer.setData(
      "application/x-redesk-files",
      JSON.stringify({ side, paths }),
    );
    e.dataTransfer.effectAllowed = "copy";
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setDragOver(false);
    if (disabledReason) return;
    const raw = e.dataTransfer.getData("application/x-redesk-files");
    if (!raw) return;
    try {
      const parsed = JSON.parse(raw) as {
        side: "local" | "remote";
        paths: string[];
      };
      if (parsed.side !== side && parsed.paths.length > 0) {
        onDropFiles(parsed.side, parsed.paths);
      }
    } catch {
      // Ignore invalid drop payload
    }
  };

  return (
    <section
      onDragOver={(e) => {
        if (disabledReason) return;
        e.preventDefault();
        setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={handleDrop}
      className="surface-card flex h-[470px] flex-col p-4"
      style={{
        borderColor: dragOver ? "var(--accent)" : undefined,
        boxShadow: dragOver ? "0 0 0 2px var(--accent-soft)" : undefined,
      }}
    >
      {/* Header + Action */}
      <div className="mb-3 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <HardDrive size={16} style={{ color: "var(--accent)" }} />
          <h2 className="text-sm font-semibold">{title}</h2>
        </div>
        <div className="flex items-center gap-1.5">{actionButton}</div>
      </div>

      {disabledReason ? (
        <div className="flex flex-1 items-center justify-center rounded-xl border border-dashed p-6 text-center text-xs" style={{ borderColor: "var(--border-strong)", color: "var(--text-muted)" }}>
          {disabledReason}
        </div>
      ) : (
        <>
          {/* Drive Pills */}
          <div className="mb-2.5 flex flex-wrap items-center gap-1.5">
            {drives.map((d) => {
              const active = currentPath
                .toUpperCase()
                .startsWith(d.letter.toUpperCase());
              return (
                <button
                  key={d.letter}
                  type="button"
                  onClick={() => onNavigate(d.letter)}
                  className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11px] font-medium border cursor-pointer"
                  style={{
                    backgroundColor: active
                      ? "var(--accent-soft)"
                      : "var(--bg-surface-muted)",
                    borderColor: active
                      ? "var(--accent)"
                      : "var(--border-subtle)",
                    color: active ? "var(--accent)" : "var(--text-secondary)",
                  }}
                >
                  <span className="font-mono-tabular font-semibold">
                    {d.letter.replace("\\", "")}
                  </span>
                  {d.totalBytes > 0 && (
                    <span style={{ color: "var(--text-muted)" }}>
                      {formatBytes(d.freeBytes)}
                    </span>
                  )}
                </button>
              );
            })}
          </div>

          {/* Path Bar + Controls */}
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (pathDraft.trim()) onNavigate(pathDraft.trim());
            }}
            className="mb-2.5 flex items-center gap-1.5"
          >
            <button
              type="button"
              onClick={goUp}
              title={t.files.upFolder}
              className="surface-card rounded-lg p-1.5 cursor-pointer"
            >
              <ArrowUp size={14} />
            </button>
            <input
              type="text"
              value={pathDraft}
              onChange={(e) => setPathDraft(e.target.value)}
              className="font-mono-tabular flex-1 rounded-lg px-2.5 py-1.5 text-xs outline-none border"
              style={{
                backgroundColor: "var(--bg-surface-muted)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            />
            <button
              type="button"
              onClick={onRefresh}
              title={t.common.refresh}
              className="surface-card rounded-lg p-1.5 cursor-pointer"
            >
              <RefreshCw size={14} className={loading ? "animate-spin" : ""} />
            </button>
            <button
              type="button"
              onClick={() => setNewFolderOpen((v) => !v)}
              title={t.files.newFolder}
              className="surface-card rounded-lg p-1.5 cursor-pointer"
            >
              <FolderPlus size={14} />
            </button>
          </form>

          {newFolderOpen && (
            <div className="mb-2.5 flex items-center gap-2">
              <input
                type="text"
                value={newFolderName}
                onChange={(e) => setNewFolderName(e.target.value)}
                placeholder={t.files.newFolderName}
                className="flex-1 rounded-lg px-2.5 py-1.5 text-xs outline-none border"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
              <button
                type="button"
                onClick={() => {
                  if (newFolderName.trim()) {
                    onCreateFolder(newFolderName.trim());
                    setNewFolderName("");
                    setNewFolderOpen(false);
                  }
                }}
                className="rounded-lg px-3 py-1.5 text-xs font-medium cursor-pointer"
                style={{
                  backgroundColor: "var(--accent)",
                  color: "var(--accent-fg)",
                }}
              >
                {t.files.createFolder}
              </button>
            </div>
          )}

          {/* File Table */}
          <div
            className="flex-1 overflow-y-auto rounded-xl border"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <table className="w-full text-left text-xs">
              <thead
                className="sticky top-0 border-b text-[11px]"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-muted)",
                }}
              >
                <tr>
                  <th className="w-7 px-2 py-2" />
                  <th className="px-2 py-2 font-medium">{t.files.colName}</th>
                  <th className="w-20 px-2 py-2 font-medium text-right">
                    {t.files.colSize}
                  </th>
                </tr>
              </thead>
              <tbody>
                {entries.length === 0 ? (
                  <tr>
                    <td
                      colSpan={3}
                      className="px-3 py-10 text-center text-xs"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {t.files.emptyFolder}
                    </td>
                  </tr>
                ) : (
                  entries.map((entry) => {
                    const checked = selectedPaths.includes(entry.path);
                    return (
                      <tr
                        key={entry.path}
                        draggable={!entry.isDir}
                        onDragStart={(e) => handleDragStart(e, entry)}
                        onDoubleClick={() => {
                          if (entry.isDir) onNavigate(entry.path);
                        }}
                        className="border-b last:border-b-0 hover:bg-black/5 dark:hover:bg-white/5"
                        style={{
                          borderColor: "var(--border-subtle)",
                          backgroundColor: checked
                            ? "var(--accent-soft)"
                            : undefined,
                        }}
                      >
                        <td className="px-2 py-1.5">
                          {!entry.isDir && (
                            <input
                              type="checkbox"
                              checked={checked}
                              onChange={() => onToggleSelect(entry.path)}
                              className="accent-[var(--accent)]"
                            />
                          )}
                        </td>
                        <td
                          className="px-2 py-1.5 cursor-pointer"
                          onClick={() => {
                            if (entry.isDir) {
                              onNavigate(entry.path);
                            } else {
                              onToggleSelect(entry.path);
                            }
                          }}
                        >
                          <div className="flex items-center gap-2">
                            {entry.isDir ? (
                              <Folder
                                size={14}
                                style={{ color: "var(--accent)" }}
                              />
                            ) : (
                              <File
                                size={14}
                                style={{ color: "var(--text-muted)" }}
                              />
                            )}
                            <span className="truncate max-w-[230px]">
                              {entry.name}
                            </span>
                          </div>
                        </td>
                        <td
                          className="font-mono-tabular px-2 py-1.5 text-right"
                          style={{ color: "var(--text-muted)" }}
                        >
                          {entry.isDir ? "—" : formatBytes(entry.sizeBytes)}
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </>
      )}
    </section>
  );
};
