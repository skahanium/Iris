import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { CommandPalette } from "./shell/CommandPalette";
import { FileTree } from "./shell/FileTree";
import { ReadOnlyDoc } from "./editor/ReadOnlyDoc";
import { bindShortcuts } from "./shell/keymap";
import { executeCommand, listCommands, readDoc } from "./ipc/commands";
import type { CommandDescriptor } from "./ipc/bindings/CommandDescriptor";
import type { DocContent } from "./ipc/bindings/DocContent";
import type { VaultInfo } from "./ipc/bindings/VaultInfo";
import styles from "./App.module.css";

export default function App() {
  const [commands, setCommands] = useState<CommandDescriptor[]>([]);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [panelOpen, setPanelOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [version, setVersion] = useState("—");
  const [vault, setVault] = useState<VaultInfo | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [doc, setDoc] = useState<DocContent | null>(null);

  useEffect(() => {
    listCommands()
      .then(setCommands)
      .catch((e: unknown) => setToast(errorText(e)));
    executeCommand("app.about")
      .then((value) => {
        const info = value as { version?: string } | null;
        if (info?.version) setVersion(info.version);
      })
      .catch(() => undefined);
  }, []);

  const openVault = useCallback(async () => {
    try {
      const picked = await open({ directory: true });
      if (typeof picked !== "string") return;
      const value = await executeCommand("app.openVault", { path: picked });
      const info = value as VaultInfo;
      setVault(info);
      setSelected(null);
      setDoc(null);
      setToast(`已打开 ${info.name}（${info.docs.length} 篇）`);
    } catch (e: unknown) {
      // 失败保留当前 vault
      setToast(errorText(e));
    }
  }, []);

  const selectDoc = useCallback(async (relPath: string) => {
    try {
      const content = await readDoc(relPath);
      setSelected(relPath);
      setDoc(content);
    } catch (e: unknown) {
      setToast(errorText(e));
    }
  }, []);

  useEffect(() => {
    return bindShortcuts([
      { key: "k", meta: true, handler: () => setPaletteOpen((open) => !open) },
      { key: "o", meta: true, handler: () => void openVault() },
    ]);
  }, [openVault]);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), 2500);
    return () => clearTimeout(timer);
  }, [toast]);

  const runCommand = useCallback(
    async (id: string) => {
      setPaletteOpen(false);
      // 需要参数的命令由外壳供给参数源（对话框），再走命令层执行
      if (id === "app.openVault") {
        await openVault();
        return;
      }
      try {
        const value = await executeCommand(id);
        setToast(describeResult(id, value));
      } catch (e: unknown) {
        setToast(errorText(e));
      }
    },
    [openVault],
  );

  return (
    <div className={styles.app}>
      <div className={styles.main}>
        <aside className={styles.sidebar}>
          <div className={styles.sidebarHeader}>
            <span>文件树</span>
            <button type="button" className={styles.openBtn} onClick={() => void openVault()}>
              打开…
            </button>
          </div>
          {vault ? (
            <FileTree
              key={vault.root}
              docs={vault.docs}
              warnings={vault.warnings}
              selected={selected}
              onSelect={(rel) => void selectDoc(rel)}
            />
          ) : (
            <div className={styles.sidebarEmpty}>打开文件夹后在此显示</div>
          )}
        </aside>

        <main className={styles.content}>
          {!vault && (
            <div className={styles.contentEmpty}>
              <p className={styles.emptyTitle}>还没有 vault</p>
              <p className={styles.emptyHint}>
                按 ⌘O 打开一个文件夹。此版本只读——编辑与保存在后续步骤接入。
              </p>
            </div>
          )}
          {vault && !doc && (
            <div className={styles.contentEmpty}>
              <p className={styles.emptyTitle}>未选择文档</p>
              <p className={styles.emptyHint}>从左侧文件树选择一篇文档。</p>
            </div>
          )}
          {doc && <ReadOnlyDoc doc={doc} />}
        </main>

        <button
          type="button"
          className={styles.panelToggle}
          onClick={() => setPanelOpen((open) => !open)}
          aria-expanded={panelOpen}
        >
          {panelOpen ? "收起面板" : "面板"}
        </button>
        {panelOpen && (
          <aside className={styles.panel}>
            <div className={styles.sidebarHeader}>属性 / 反链</div>
            <div className={styles.sidebarEmpty}>占位（M1）</div>
          </aside>
        )}
      </div>

      <footer className={styles.statusbar}>
        <span>Iris {version}</span>
        <span>
          {vault ? `${vault.name} · ${vault.docs.length} 篇` : "未打开 vault"}
        </span>
        <span>{commands.length} 条命令</span>
      </footer>

      {paletteOpen && (
        <CommandPalette
          commands={commands}
          onExecute={(id) => void runCommand(id)}
          onClose={() => setPaletteOpen(false)}
        />
      )}

      {toast && <div className={styles.toast}>{toast}</div>}
    </div>
  );
}

function describeResult(id: string, value: unknown): string {
  if (id === "app.about" && value && typeof value === "object") {
    const info = value as { name?: string; version?: string };
    return `${info.name ?? "Iris"} ${info.version ?? ""}`.trim();
  }
  return `已执行：${id}`;
}

function errorText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) {
    return String((e as { message: unknown }).message);
  }
  return String(e);
}
