// 首屏「扉页」：未打开库时的唯一入口。
//
// 无库时不再渲染编辑器外壳（空侧栏 / 禁用的顶栏按钮 / 工具列 / 状态栏），
// 而是纸面单栏：书眉 → 标识与标题 → 目录式「打开文件夹」→ 最近打开索引 → 页脚。
// 本组件是纯展示壳：不读 localStorage、不调 IPC，最近库与动作全部由 App 注入。

import { useEffect, useRef, useState } from "react";
import { GearIcon } from "./icons";
import { recentLabel, type RecentVault } from "./recentVaults";
import { hintKey } from "./shortcutLabel";
import styles from "./Launcher.module.css";

export interface LauncherProps {
  recentVaults: readonly RecentVault[];
  /** 应用版本；"—" 或空串不显示版本段 */
  version: string;
  onOpenVault: () => void;
  onOpenRecent: (path: string) => void;
  onRemoveRecent: (path: string) => void;
  onOpenSettings: () => void;
}

/** 导引点线：用文本字符 + 裁切构成，是整页唯一装饰，不画 border / 背景图。 */
const GUIDE_DOTS = Array.from({ length: 64 }, () => "·").join(" ");

function LauncherMark() {
  return (
    <svg
      className={styles.mark}
      width="56"
      height="56"
      viewBox="0 0 64 64"
      aria-hidden="true"
      focusable="false"
    >
      <rect className={styles.markPlate} width="64" height="64" rx="13" />
      <rect className={styles.markSheet} x="16" y="15" width="30" height="30" rx="6.5" />
      <circle className={styles.markDot} cx="42.5" cy="42.5" r="6.8" />
    </svg>
  );
}

export function Launcher({
  recentVaults,
  version,
  onOpenVault,
  onOpenRecent,
  onRemoveRecent,
  onOpenSettings,
}: LauncherProps) {
  const [menuPath, setMenuPath] = useState<string | null>(null);
  const menuAnchorRef = useRef<HTMLDivElement | null>(null);
  const menuItemRef = useRef<HTMLButtonElement | null>(null);
  const triggerRefs = useRef(new Map<string, HTMLButtonElement>());

  useEffect(() => {
    if (!menuPath) return;
    menuItemRef.current?.focus();

    const onPointerDown = (event: PointerEvent) => {
      if (!menuAnchorRef.current?.contains(event.target as Node)) {
        setMenuPath(null);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      triggerRefs.current.get(menuPath)?.focus();
      setMenuPath(null);
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [menuPath]);

  const showVersion = version !== "" && version !== "—";

  return (
    <main className={styles.page} data-launcher>
      <header className={styles.runningHead} aria-hidden="true">
        <span className={styles.runningBrand}>Iris</span>
        <span className={styles.runningKind}>Markdown 笔记库</span>
      </header>

      <div className={styles.center}>
        <div className={styles.hero}>
          <LauncherMark />
          <h1 className={styles.title}>Iris</h1>
          <p className={styles.tagline}>本地优先的 Markdown 笔记库。</p>
          <p className={styles.subline}>文件始终留在本地，不会上传。</p>
        </div>

        <div className={styles.column}>
          <button
            type="button"
            className={styles.openButton}
            onClick={onOpenVault}
            data-launcher-open
          >
            <span className={styles.openLabel}>打开文件夹</span>
            <span className={styles.guideDots} aria-hidden="true">
              {GUIDE_DOTS}
            </span>
            <span className={styles.keyHint}>{hintKey("O")}</span>
          </button>

          {recentVaults.length === 0 ? (
            <p className={styles.emptyHint}>
              也可以直接新建一个空文件夹。打开过的库会出现在这里。
            </p>
          ) : (
            <section className={styles.recent} aria-labelledby="launcher-recent-title">
              <h2 className={styles.recentHead} id="launcher-recent-title">
                最近打开
              </h2>
              <ul className={styles.recentList}>
                {recentVaults.map((item) => {
                  const menuOpen = menuPath === item.path;
                  return (
                    <li key={item.path} className={styles.recentRow} data-launcher-recent>
                      <button
                        type="button"
                        className={styles.recentMain}
                        onClick={() => onOpenRecent(item.path)}
                      >
                        <span className={styles.recentName}>{item.name}</span>
                      </button>
                      <span className={styles.recentTime}>{recentLabel(item.openedAt)}</span>
                      <div
                        className={styles.menuAnchor}
                        ref={menuOpen ? menuAnchorRef : undefined}
                        data-launcher-menu-anchor={menuOpen ? "true" : undefined}
                      >
                        <button
                          type="button"
                          className={styles.moreIcon}
                          ref={(el) => {
                            if (el) triggerRefs.current.set(item.path, el);
                            else triggerRefs.current.delete(item.path);
                          }}
                          aria-label={`${item.name} 的更多操作`}
                          aria-haspopup="menu"
                          aria-expanded={menuOpen}
                          onClick={() => setMenuPath(menuOpen ? null : item.path)}
                          data-launcher-more
                        >
                          ⋯
                        </button>
                        {menuOpen && (
                          <div className={styles.menu} role="menu" aria-label="最近打开的操作">
                            <button
                              type="button"
                              role="menuitem"
                              className={styles.menuItem}
                              ref={menuItemRef}
                              onClick={() => {
                                onRemoveRecent(item.path);
                                setMenuPath(null);
                              }}
                              data-launcher-remove
                            >
                              从列表移除
                            </button>
                          </div>
                        )}
                      </div>
                    </li>
                  );
                })}
              </ul>
            </section>
          )}
        </div>
      </div>

      <footer className={styles.foot} data-launcher-footer>
        <button
          type="button"
          className={styles.settingsButton}
          onClick={onOpenSettings}
          aria-label="设置"
          data-launcher-settings
        >
          <GearIcon size={14} className={styles.settingsIcon} />
          <span>设置</span>
        </button>
        {showVersion && (
          <span className={styles.version} data-launcher-version>
            版本 {version}
          </span>
        )}
      </footer>
    </main>
  );
}
