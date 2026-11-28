// S3：右侧反链面板。只读展示，点击条目由宿主完成导航与定位。

import type { LinkRecord } from "../ipc/bindings/LinkRecord";
import {
  backlinkExcerpt,
  groupBacklinks,
  isCurrentBlock,
  sourceTitle,
} from "./backlinks";
import styles from "./BacklinksPanel.module.css";

export type PanelTab = "outline" | "backlinks";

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
  onTab: (tab: PanelTab) => void;
  onClose: () => void;
  onGoTo: (item: LinkRecord) => void;
}

export function BacklinksPanel({
  doc,
  tab,
  items,
  state,
  currentBlockId,
  titles,
  onTab,
  onClose,
  onGoTo,
}: BacklinksPanelProps) {
  const groups = groupBacklinks(items);
  const dangling = items.filter((item) => item.status === "dangling").length;

  return (
    <aside className={styles.panel} aria-label="反链面板">
      <div className={styles.tabs} role="tablist" aria-label="右侧面板">
        <button
          type="button"
          role="tab"
          aria-selected={tab === "outline"}
          className={styles.tab}
          onClick={() => onTab("outline")}
        >
          大纲
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "backlinks"}
          className={styles.tab}
          onClick={() => onTab("backlinks")}
        >
          反链
        </button>
        <button
          type="button"
          className={styles.collapse}
          onClick={onClose}
          aria-label="收起面板"
          title="收起面板"
        >
          »
        </button>
      </div>

      {tab === "outline" ? (
        <div className={styles.body} role="tabpanel" aria-label="大纲">
          <p className={styles.empty}>大纲将在 S4 提供。</p>
        </div>
      ) : (
        <div className={styles.body} role="tabpanel" aria-label="反链">
          <div className={styles.count}>
            反向链接 · {state.kind === "ready" ? items.length : "—"}
            {state.kind === "ready" && dangling > 0 && (
              <span className={styles.countDangling}>悬空 {dangling}</span>
            )}
          </div>

          {!doc && <p className={styles.empty}>先打开一篇文档。</p>}
          {doc && state.kind === "loading" && (
            <p className={styles.empty}>正在查询反链…</p>
          )}
          {doc && state.kind === "error" && (
            <p className={styles.error} role="alert">
              索引不可用：{state.message || "请稍后重试"}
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
                      aria-label={`跳转到 ${sourceTitle(group.sourceDoc, titles)} ${item.source_block}`}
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
                      {hanging && <span className={styles.dangling}>悬空</span>}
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
