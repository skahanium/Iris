// 编辑区右缘竖直悬浮按钮列（v0.11.19，ADR-0038）：命令面板（⌘K）与导出。
// 顶栏右簇拆分后的承接面：搜索按钮砍除（能力并入统一搜索），导出与命令入口
// 移到这里。悬浮于编辑区右缘垂直居中；`--raised` 面，不加投影、不加结构线
// （spec §3.5 反模式红线 + 规则 16）。

import { Button } from "./components/Button";
import { CommandIcon, DownloadIcon } from "./icons";
import styles from "./EditorRail.module.css";

export interface EditorRailProps {
  /** 打开命令面板（⌘K）。 */
  onOpenPalette: () => void;
  /** ⌘K 的平台化提示键（macOS ⌘ / Windows Ctrl）。 */
  paletteHint?: string;
  /** 导出当前文档。 */
  onExport: () => void;
  /** 是否有活动文档可导出（无则禁用并给 tooltip，沿用原顶栏按钮语义）。 */
  canExport?: boolean;
}

export function EditorRail({
  onOpenPalette,
  paletteHint = "⌘K",
  onExport,
  canExport = false,
}: EditorRailProps) {
  return (
    <div className={styles.rail} data-chrome-rail>
      <Button
        size="icon"
        type="button"
        className={styles.railButton}
        onClick={onOpenPalette}
        aria-label={`命令面板（${paletteHint}）`}
        title={`命令面板（${paletteHint}）`}
        data-chrome-palette
      >
        <CommandIcon size={16} />
      </Button>
      <Button
        size="icon"
        type="button"
        className={styles.railButton}
        onClick={onExport}
        disabled={!canExport}
        aria-label="导出当前文档"
        title={canExport ? "导出当前文档" : "先打开一篇文档"}
        data-chrome-export
      >
        <DownloadIcon size={16} />
      </Button>
    </div>
  );
}
