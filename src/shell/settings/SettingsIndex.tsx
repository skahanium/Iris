// 设置 · 索引与维护页签（v0.16.3）。
// 三组：索引状态（只读；状态栏同源）、维护（全量重建 / 全量校验两条既有长任务入口，
// 确认与启动由 App 注入）、解析错误（只读清单，计数以清单长度为准，0 条整段不渲染）。
// 纯展示 + 回调：本组件不 invoke、不轮询、不新建数据源；关闭面板不中止任务（App 持有）。
// 无库时整段不渲染，只留一句提示，不留点了没反应的死控件。

import type { SettingsPanelProps } from "../SettingsPanel";
import { UI_COPY } from "../copy";
import styles from "../SettingsPanel.module.css";

type SettingsIndexProps = Pick<
  SettingsPanelProps,
  "hasVault" | "indexInfo" | "parseErrors" | "longTask" | "onStartIndexTask" | "onCancelIndexTask"
>;

export function SettingsIndex({
  hasVault = false,
  indexInfo = null,
  parseErrors = [],
  longTask = null,
  onStartIndexTask,
  onCancelIndexTask,
}: SettingsIndexProps) {
  if (!hasVault) {
    return (
      <>
        <h3 className={styles.heading}>索引与维护</h3>
        <p className={styles.note}>打开 vault 后可查看索引状态。</p>
      </>
    );
  }

  const stateText = !indexInfo
    ? "正在读取索引状态…"
    : indexInfo.state === "indexing"
      ? `索引中 ${indexInfo.done}/${indexInfo.total}`
      : indexInfo.state === "unavailable"
        ? UI_COPY.indexUnavailable
        : "索引完成";
  const unavailableReason =
    indexInfo?.state === "unavailable" && indexInfo.reason ? indexInfo.reason : null;
  const progressText = longTask
    ? longTask.total > 0
      ? `进度 ${longTask.done}/${longTask.total}`
      : "正在准备…"
    : "";

  return (
    <>
      <h3 className={styles.heading}>索引与维护</h3>

      <div className={styles.group} data-settings-group="index-status">
        <div className={styles.groupHead}>索引状态</div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>当前状态</div>
            <div className={styles.hint}>
              {unavailableReason
                ? `原因：${unavailableReason}`
                : "与状态栏同源，随索引事件刷新。"}
            </div>
          </div>
          <output
            className={styles.value}
            data-testid="index-state-value"
            aria-label="当前索引状态"
          >
            {stateText}
          </output>
        </div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>已索引文档数</div>
            <div className={styles.hint}>索引中已收录的笔记篇数。</div>
          </div>
          <output
            className={styles.value}
            data-testid="index-docs-value"
            aria-label="已索引文档数"
          >
            {indexInfo ? `${indexInfo.docs} 篇` : "—"}
          </output>
        </div>
      </div>

      <div className={styles.group} data-settings-group="maintenance">
        <div className={styles.groupHead}>维护</div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>重建索引</div>
            <div className={styles.hint}>
              重新扫描全库并重建索引；期间保存与检索会变慢，文件本身不会被修改。
            </div>
          </div>
          <button
            type="button"
            className={styles.action}
            data-settings-control="index-rebuild"
            disabled={Boolean(longTask) || !onStartIndexTask}
            onClick={() => onStartIndexTask?.("index.rebuild")}
          >
            全量重建索引
          </button>
        </div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>校验索引</div>
            <div className={styles.hint}>核对索引与文件是否一致；文件本身不会被修改。</div>
          </div>
          <button
            type="button"
            className={styles.action}
            data-settings-control="index-verify"
            disabled={Boolean(longTask) || !onStartIndexTask}
            onClick={() => onStartIndexTask?.("index.verify")}
          >
            全量校验索引与文件一致
          </button>
        </div>
        {longTask && (
          <div className={styles.field} role="status">
            <div className={styles.fieldCopy}>
              <div className={styles.label}>{longTask.label}</div>
              <div className={styles.hint}>{progressText} · 关闭设置面板不会中止任务</div>
            </div>
            <button
              type="button"
              className={styles.action}
              data-settings-control="index-task-cancel"
              disabled={longTask.cancelling || !onCancelIndexTask}
              onClick={() => onCancelIndexTask?.()}
            >
              {longTask.cancelling ? "正在取消…" : "取消"}
            </button>
          </div>
        )}
      </div>

      {parseErrors.length > 0 && (
        <div className={styles.group} data-settings-group="parse-errors">
          <div className={styles.groupHead}>解析错误</div>
          <div className={styles.field}>
            <div className={styles.fieldCopy}>
              <div className={styles.label}>解析错误数</div>
              <div className={styles.hint}>取解析错误清单长度，与状态栏同源。</div>
            </div>
            <output
              className={styles.value}
              data-testid="parse-error-count"
              aria-label="解析错误数"
            >
              {parseErrors.length} 条
            </output>
          </div>
          <ul className={styles.parseErrorList}>
            {parseErrors.map((error) => (
              <li key={error.path} className={styles.parseErrorRow}>
                <span className={styles.parseErrorPath}>{error.path}</span>
                <span className={styles.parseErrorMessage}>{error.message}</span>
              </li>
            ))}
          </ul>
          <p className={styles.hint}>只读；修复请打开对应笔记。</p>
        </div>
      )}
    </>
  );
}
