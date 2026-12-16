// S3/S4：右侧面板。反链与大纲只读展示，点击条目由宿主完成导航与定位。

import { useEffect, useState } from "react";
import type { LinkRecord } from "../ipc/bindings/LinkRecord";
import type { OutlineItem } from "../ipc/bindings/OutlineItem";
import {
  backlinkExcerpt,
  groupBacklinks,
  isCurrentBlock,
  sourceTitle,
} from "./backlinks";
import { indexErrorText } from "./copy";
import { Button } from "./components/Button";
import { ChevronRightIcon } from "./icons";
import { currentOutlineIndex, outlineRows, toggleCollapsed } from "./outline";
import { useOutlineOffset, type OutlineOffsetStore } from "./outlineOffset";
import styles from "./BacklinksPanel.module.css";
import { UI_COPY } from "./copy";

export type PanelTab = "outline" | "backlinks" | "properties";

export interface BacklinksState {
  kind: "idle" | "loading" | "ready" | "error";
  message?: string;
}

export interface BacklinksPanelProps {
  doc: string | null;
  tab: PanelTab;
  items: LinkRecord[];
  state: BacklinksState;
  currentBlockId: string | null;
  /** source_doc → 标题；缺失时退回路径。 */
  titles: Record<string, string>;
  /** 大纲（S4）：与文档同源的标题清单。 */
  outlineItems: OutlineItem[];
  outlineState: BacklinksState;
  /** 大纲当前标题高亮的光标偏移 store（v0.12.12：状态下沉，App 不因选区重渲染）。 */
  offsetStore: OutlineOffsetStore;
  /** 属性面板内容（M1b S3）：tab=properties 时渲染。 */
  propertiesBody?: React.ReactNode;
  /** 右栏宽度由宿主拖拽/记忆。 */
  width?: number;
  /** 关闭动画期间为 true；宿主在 `--dur-exit`（120ms）后卸载。 */
  closing?: boolean;
  onTab: (tab: PanelTab) => void;
  onGoTo: (item: LinkRecord) => void;
  onGoToOutline: (item: OutlineItem) => void;
}

export function BacklinksPanel({
  doc,
  tab,
  items,
  state,
  currentBlockId,
  titles,
  outlineItems,
  outlineState,
  offsetStore,
  propertiesBody,
  width,
  closing,
  onTab,
  onGoTo,
  onGoToOutline,
}: BacklinksPanelProps) {
  const groups = groupBacklinks(items);
  const dangling = items.filter((item) => item.status === "dangling").length;
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set());
  // 折叠按块地址记录，地址跨文档不通用：换文档必须重置（S4）。
  useEffect(() => {
    setCollapsed(new Set());
  }, [doc]);
  const rows = outlineRows(outlineItems, collapsed);
  const currentOffset = useOutlineOffset(offsetStore);
  const currentIndex = currentOutlineIndex(outlineItems, currentOffset);

  const tabOrder: PanelTab[] = ["outline", "backlinks", "properties"];
  const moveTab = (from: PanelTab, step: number) => {
    const index = tabOrder.indexOf(from);
    const next = tabOrder[(index + step + tabOrder.length) % tabOrder.length];
    onTab(next);
    requestAnimationFrame(() => {
      document.getElementById(`panel-tab-${next}`)?.focus();
    });
  };

  return (
    <aside
      id="right-panel"
      className={styles.panel}
      style={width ? { width } : undefined}
      aria-label="右侧面板"
      data-right-panel
      data-closing={closing ? "true" : undefined}
    >
      <div className={styles.tabs} role="tablist" aria-label="右侧面板">
        <button
          type="button"
          id="panel-tab-outline"
          role="tab"
          aria-selected={tab === "outline"}
          aria-controls="panel-outline"
          tabIndex={tab === "outline" ? 0 : -1}
          className={styles.tab}
          onClick={() => onTab("outline")}
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
              event.preventDefault();
              moveTab(tab, event.key === "ArrowRight" ? 1 : -1);
            }
          }}
        >
          大纲
        </button>
        <button
          type="button"
          id="panel-tab-backlinks"
          role="tab"
          aria-selected={tab === "backlinks"}
          aria-controls="panel-backlinks"
          tabIndex={tab === "backlinks" ? 0 : -1}
          className={styles.tab}
          onClick={() => onTab("backlinks")}
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
              event.preventDefault();
              moveTab(tab, event.key === "ArrowRight" ? 1 : -1);
            }
          }}
        >
          反链
        </button>
        <button
          type="button"
          id="panel-tab-properties"
          role="tab"
          aria-selected={tab === "properties"}
          aria-controls="panel-properties"
          tabIndex={tab === "properties" ? 0 : -1}
          className={styles.tab}
          onClick={() => onTab("properties")}
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
              event.preventDefault();
              moveTab(tab, event.key === "ArrowRight" ? 1 : -1);
            }
          }}
        >
          属性
        </button>
      </div>

      {tab === "properties" ? (
        <div
          className={styles.body}
          id="panel-properties"
          role="tabpanel"
          aria-labelledby="panel-tab-properties"
        >
          {propertiesBody}
        </div>
      ) : tab === "outline" ? (
        <div
          className={styles.body}
          id="panel-outline"
          role="tabpanel"
          aria-labelledby="panel-tab-outline"
        >
          {!doc && <p className={styles.empty}>{UI_COPY.needDoc}。</p>}
          {doc && outlineState.kind === "loading" && (
            <p className={styles.loading} role="status">
              正在生成大纲…
            </p>
          )}
          {doc && outlineState.kind === "error" && (
            <p className={styles.error} role="alert">
              {indexErrorText(outlineState.message)}
            </p>
          )}
          {doc && outlineState.kind === "ready" && rows.length === 0 && (
            <p className={styles.empty}>这篇文档还没有标题。</p>
          )}
          {doc &&
            outlineState.kind === "ready" &&
            rows.map((row) => {
              const active = outlineItems.indexOf(row.item) === currentIndex;
              return (
                <div
                  className={styles.outlineRow}
                  key={row.item.address}
                  data-depth={row.depth}
                >
                  {row.hasChildren ? (
                    <Button size="icon"
                      type="button"
                      className={styles.outlineToggle}
                      aria-label={row.collapsed ? "展开" : "折叠"}
                      title={row.collapsed ? "展开" : "折叠"}
                      onClick={() => setCollapsed(toggleCollapsed(collapsed, row.item.address))}
                    >
                      {/*
                        v0.9.0 S9：单图标 + data-open 旋转，不是两个图标硬切。
                        spec §3.5「动效」把 caret 朝向列为**必须可过渡**的量；此前
                        `row.collapsed ? <ChevronRight/> : <ChevronDown/>` 是硬切，
                        与契约冲突（FileTree 的 caret 早就是旋转的，这里漏了）。
                      */}
                      <ChevronRightIcon size={12} data-open={row.collapsed ? undefined : "true"} />
                    </Button>
                  ) : (
                    <span className={styles.outlineToggleSpacer} />
                  )}
                  <button
                    type="button"
                    className={styles.outlineItem}
                    data-current={active ? "true" : "false"}
                    title={row.item.text || row.item.address}
                    aria-label={`跳转到 ${row.item.text || row.item.address}`}
                    onClick={() => onGoToOutline(row.item)}
                  >
                    {row.item.text || "（无标题）"}
                  </button>
                </div>
              );
            })}
        </div>
      ) : (
        <div
          className={styles.body}
          id="panel-backlinks"
          role="tabpanel"
          aria-labelledby="panel-tab-backlinks"
        >
          {!(state.kind === "ready" && items.length === 0) && (
            <div className={styles.count}>
              反向链接 · {state.kind === "ready" ? items.length : "—"}
              {state.kind === "ready" && dangling > 0 && (
                <span className={styles.countDangling}>悬空 {dangling}</span>
              )}
            </div>
          )}

          {!doc && <p className={styles.empty}>{UI_COPY.needDoc}。</p>}
          {doc && state.kind === "loading" && (
            <p className={styles.loading} role="status">
              正在查询反链…
            </p>
          )}
          {doc && state.kind === "error" && (
            <p className={styles.error} role="alert">
              {indexErrorText(state.message)}
            </p>
          )}
          {doc && state.kind === "ready" && groups.length === 0 && (
            <p className={styles.empty}>还没有反向链接。</p>
          )}

          {doc &&
            state.kind === "ready" &&
            groups.map((group) => (
              <section className={styles.group} key={group.sourceDoc}>
                <h3
                  className={styles.groupTitle}
                  title={group.sourceDoc}
                >
                  {sourceTitle(group.sourceDoc, titles)}
                </h3>
                {group.items.map((item, index) => {
                  const current = isCurrentBlock(item, currentBlockId);
                  const hanging = item.status === "dangling";
                  const excerpt = backlinkExcerpt(item);
                  return (
                    <button
                      type="button"
                      className={styles.item}
                      data-current={current ? "true" : "false"}
                      data-dangling={hanging ? "true" : "false"}
                      key={`${group.sourceDoc}-${item.source_block}-${index}`}
                      title={`${group.sourceDoc} ${item.source_block}`}
                      aria-label={`跳转到 ${sourceTitle(group.sourceDoc, titles)} 的引用`}
                      onClick={() => onGoTo(item)}
                    >
                      <span className={styles.excerpt}>
                        {excerpt.before}
                        <span className={styles.ref}>{excerpt.ref}</span>
                        {excerpt.after}
                        {hanging && (
                          <span className={styles.danglingNote}>
                            （目标已删除）
                          </span>
                        )}
                      </span>
                    </button>
                  );
                })}
              </section>
            ))}
        </div>
      )}
    </aside>
  );
}
