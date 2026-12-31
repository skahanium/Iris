// 设置 · 外观页签（v0.16.1 拆分）。
// 分组顺序固定为「主题 / 正文排版 / 启动」；正文排版依次为字号、栏宽、字体、
// 强调色、段首缩进、章节编号。纯展示 + 回调：偏好读写与失败提示由 App 注入，
// 本组件不 invoke、不读 localStorage。

import {
  CONTENT_WIDTH_MAX,
  CONTENT_WIDTH_MIN,
  FONT_SIZE_MAX,
  FONT_SIZE_MIN,
  type Theme,
} from "../appearance";
import type { SettingsPanelProps } from "../SettingsPanel";
import styles from "../SettingsPanel.module.css";

type SettingsAppearanceProps = Pick<
  SettingsPanelProps,
  "prefs" | "onChange" | "onMarker" | "autoOpenLastVault" | "onAutoOpenLastVaultChange"
>;

export function SettingsAppearance({
  prefs,
  onChange,
  onMarker,
  autoOpenLastVault = true,
  onAutoOpenLastVaultChange,
}: SettingsAppearanceProps) {
  const setTheme = (theme: Theme) => {
    if (theme === prefs.theme) return;
    onChange({ theme });
    onMarker?.("settings_theme", { theme });
  };
  const setFontSize = (fontSize: number) => {
    if (fontSize === prefs.fontSize) return;
    onChange({ fontSize });
    onMarker?.("settings_font_size", { fontSize });
  };
  const setContentWidth = (contentWidth: number) => {
    if (contentWidth === prefs.contentWidth) return;
    onChange({ contentWidth });
    onMarker?.("settings_content_width", { contentWidth });
  };
  const setFontProse = (fontProse: string) => {
    if (fontProse === prefs.fontProse) return;
    onChange({ fontProse });
    onMarker?.("settings_font_prose", { fontProse });
  };
  const setAccentColor = (accentColor: string) => {
    if (accentColor === prefs.accentColor) return;
    onChange({ accentColor });
    onMarker?.("settings_accent_color", { accentColor });
  };
  const setParagraphIndent = (on: boolean) => {
    if (on === prefs.paragraphIndent) return;
    onChange({ paragraphIndent: on });
    onMarker?.("settings_paragraph_indent", { paragraphIndent: on });
  };
  const setHeadingNumbering = (on: boolean) => {
    if (on === prefs.headingNumbering) return;
    onChange({ headingNumbering: on });
    onMarker?.("settings_heading_numbering", { headingNumbering: on });
  };
  const setAutoOpenLastVault = (on: boolean) => {
    if (on === autoOpenLastVault) return;
    onAutoOpenLastVaultChange?.(on);
    onMarker?.("settings_auto_open_last_vault", { value: on });
  };

  return (
    <>
      <h3 className={styles.heading}>外观</h3>

      <div className={styles.group} data-settings-group="theme">
        <div className={styles.groupHead}>主题</div>
        <div className={styles.tiles} role="group" aria-label="主题">
          {(
            [
              { value: "light", label: "浅色", tone: "light" },
              { value: "dark", label: "深色", tone: "dark" },
              { value: "system", label: "跟随系统", tone: "auto" },
            ] as const
          ).map((option) => (
            <button
              key={option.value}
              type="button"
              className={styles.tile}
              data-tone={option.tone}
              aria-pressed={prefs.theme === option.value}
              data-settings-control={`theme-${option.value}`}
              onClick={() => setTheme(option.value)}
            >
              <span className={styles.tileSwatch} aria-hidden="true">
                <i />
                <i />
              </span>
              <span className={styles.tileCaption}>{option.label}</span>
            </button>
          ))}
        </div>
        <p className={styles.hint}>
          跟随系统会按 macOS / Windows 的深浅设置切换。改动立即生效。
        </p>
      </div>

      <div className={styles.group} data-settings-group="typography">
        <div className={styles.groupHead}>正文排版</div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>正文字号</div>
            <div className={styles.hint}>长文阅读建议 17–19 px。</div>
          </div>
          <div className={styles.range}>
            <input
              type="range"
              min={FONT_SIZE_MIN}
              max={FONT_SIZE_MAX}
              step={1}
              value={prefs.fontSize}
              aria-label="正文字号"
              data-settings-control="font-size"
              onChange={(event) => setFontSize(Number(event.target.value))}
            />
            <output className={styles.value} data-testid="font-size-value">
              {prefs.fontSize} px
            </output>
          </div>
        </div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>正文栏宽</div>
            <div className={styles.hint}>每行字数。行太长会看得累，太短会显得碎。</div>
          </div>
          <div className={styles.range}>
            <input
              type="range"
              min={CONTENT_WIDTH_MIN}
              max={CONTENT_WIDTH_MAX}
              step={2}
              value={prefs.contentWidth}
              aria-label="正文栏宽"
              data-settings-control="content-width"
              onChange={(event) => setContentWidth(Number(event.target.value))}
            />
            <output className={styles.value} data-testid="content-width-value">
              {prefs.contentWidth} 字
            </output>
          </div>
        </div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>正文字体</div>
            <div className={styles.hint}>正文与标题的衬线字体。留空使用系统默认。</div>
          </div>
          <input
            type="text"
            className={styles.textInput}
            value={prefs.fontProse}
            placeholder="如 Songti SC, Georgia, serif"
            aria-label="正文字体"
            data-settings-control="font-prose"
            onChange={(event) => setFontProse(event.target.value)}
          />
        </div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>强调色</div>
            <div className={styles.hint}>链接与当前块标记的颜色。留空使用朱砂。</div>
          </div>
          <input
            type="color"
            className={styles.colorInput}
            value={prefs.accentColor || "#a8352a"}
            aria-label="强调色"
            data-settings-control="accent-color"
            onChange={(event) => setAccentColor(event.target.value)}
          />
        </div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>段首缩进</div>
            <div className={styles.hint}>为正文段落首行缩进 2em（中文排版惯例）。</div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={prefs.paragraphIndent}
            aria-label="段首缩进"
            className={styles.switch}
            data-settings-control="paragraph-indent"
            onClick={() => setParagraphIndent(!prefs.paragraphIndent)}
          >
            <span className={styles.switchTrack} aria-hidden="true">
              <span className={styles.switchKnob} />
            </span>
          </button>
        </div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>章节编号</div>
            <div className={styles.hint}>
              为 H1–H3 标题自动编号（1 / 1.1 / 1.1.1）。图与表的题注不受影响。
            </div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={prefs.headingNumbering}
            aria-label="章节编号"
            className={styles.switch}
            data-settings-control="heading-numbering"
            onClick={() => setHeadingNumbering(!prefs.headingNumbering)}
          >
            <span className={styles.switchTrack} aria-hidden="true">
              <span className={styles.switchKnob} />
            </span>
          </button>
        </div>
      </div>

      <div className={styles.group} data-settings-group="startup">
        <div className={styles.groupHead}>启动</div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>启动时自动打开上次的库</div>
            <div className={styles.hint}>关闭后，每次启动都停在扉页。</div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={autoOpenLastVault}
            aria-label="启动时自动打开上次的库"
            className={styles.switch}
            data-settings-control="auto-open-last-vault"
            onClick={() => setAutoOpenLastVault(!autoOpenLastVault)}
          >
            <span className={styles.switchTrack} aria-hidden="true">
              <span className={styles.switchKnob} />
            </span>
          </button>
        </div>
      </div>
    </>
  );
}
