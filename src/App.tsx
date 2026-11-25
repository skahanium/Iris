import { useCallback, useEffect, useState } from "react";
import { CommandPalette } from "./shell/CommandPalette";
import { bindShortcuts } from "./shell/keymap";
import { executeCommand, listCommands } from "./ipc/commands";
import type { CommandDescriptor } from "./ipc/bindings/CommandDescriptor";
import styles from "./App.module.css";

export default function App() {
  const [commands, setCommands] = useState<CommandDescriptor[]>([]);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [panelOpen, setPanelOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [version, setVersion] = useState("—");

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

  useEffect(() => {
    return bindShortcuts([
      { key: "k", meta: true, handler: () => setPaletteOpen((open) => !open) },
    ]);
  }, []);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), 2500);
    return () => clearTimeout(timer);
  }, [toast]);

  const runCommand = useCallback(async (id: string) => {
    setPaletteOpen(false);
    try {
      const value = await executeCommand(id);
      setToast(describeResult(id, value));
    } catch (e: unknown) {
      setToast(errorText(e));
    }
  }, []);

  return (
    <div className={styles.app}>
      <div className={styles.main}>
        <aside className={styles.sidebar}>
          <div className={styles.sidebarHeader}>文件树</div>
          <div className={styles.sidebarEmpty}>打开文件夹后在此显示（S1）</div>
        </aside>

        <main className={styles.content}>
          <div className={styles.contentEmpty}>
            <p className={styles.emptyTitle}>还没有 vault</p>
            <p className={styles.emptyHint}>
              打开文件夹、编辑与保存在后续步骤接入。按 ⌘K 查看已注册命令。
            </p>
          </div>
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
        <span>{commands.length} 条命令</span>
        <span>未打开 vault</span>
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
