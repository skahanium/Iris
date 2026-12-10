// 设置面板薄壳（M2 S1，spec §3.5 / 设计屏 6）。
// 五项（v0.8.0 起，spec §3.5）：主题深浅、正文字号、正文栏宽、章节编号（开关，默认关）、关于；
// 偏好为应用级，不写 vault。
// 浮层语言复用共享 Modal：半透明墨色遮罩、焦点陷阱、Esc 关闭。

import { useEffect, useId, useRef, useState } from "react";
import { Modal } from "./Modal";
import {
  CONTENT_WIDTH_MAX,
  CONTENT_WIDTH_MIN,
  FONT_SIZE_MAX,
  FONT_SIZE_MIN,
  type Appearance,
  type Theme,
} from "./appearance";
import styles from "./SettingsPanel.module.css";

export interface SettingsPanelProps {
  open: boolean;
  prefs: Appearance;
  version: string;
  build: string;
  platform: string;
  /** 偏好读取/写入失败的提示；null 表示正常。 */
  error: string | null;
  onChange: (patch: Partial<Appearance>) => void;
  onClose: () => void;
  onMarker?: (step: string, data?: unknown) => void;
}

type Tab = "appearance" | "about";

export function SettingsPanel({
  open,
  prefs,
  version,
  build,
  platform,
  error,
  onChange,
  onClose,
  onMarker,
}: SettingsPanelProps) {
  const [tab, setTab] = useState<Tab>("appearance");
  const titleId = useId();
  const markerRef = useRef(onMarker);
  markerRef.current = onMarker;

  // E1 仅：输出控件视口矩形，验收脚本不依赖 Tab 顺序。
  useEffect(() => {
    if (!open || !markerRef.current) return;
    let tries = 0;
    const rect = (el: Element) => {
      const r = el.getBoundingClientRect();
      return { x: r.x, y: r.y, w: r.width, h: r.height };
    };
    const measure = () => {
      const controls = Array.from(
        document.querySelectorAll<HTMLElement>("[data-settings-control]"),
      ).map((el) => ({
        key: el.dataset.settingsControl ?? "",
        ...rect(el),
      }));
      const panelEl = document.querySelector<HTMLElement>("[data-modal]");
      const panel = panelEl ? rect(panelEl) : null;
      if (controls.length === 0 && tries < 10) {
        tries += 1;
        requestAnimationFrame(measure);
        return;
      }
      void markerRef.current?.("settings_geometry", {
        tab,
        viewport: { w: window.innerWidth, h: window.innerHeight },
        panel,
        controls,
      });
    };
    const frame = requestAnimationFrame(measure);
    // 浮层有 160ms 进入动画；动画结束再量一次，避免 E1 点到缩放中的坐标。
    const settled = setTimeout(measure, 240);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(settled);
    };
  }, [open, tab]);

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

  return (
    <Modal
      open={open}
      onClose={onClose}
      labelledBy={titleId}
      className={styles.panel}
      testId="settings-panel"
    >
      <div className={styles.layout}>
        <nav className={styles.nav} aria-label="设置分类">
          <h2 id={titleId} className={styles.title}>
            设置
          </h2>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "appearance" ? "page" : undefined}
            data-settings-control="nav-appearance"
            onClick={() => setTab("appearance")}
          >
            外观
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "about" ? "page" : undefined}
            data-settings-control="nav-about"
            onClick={() => setTab("about")}
          >
            关于
          </button>
        </nav>

        <section className={styles.body} aria-labelledby={titleId}>
          {error && (
            <p className={styles.error} role="alert">
              {error}
            </p>
          )}

          {tab === "appearance" ? (
            <>
              <h3 className={styles.heading}>外观</h3>

              <div className={styles.group}>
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

              <div className={styles.group}>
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
                    <div className={styles.hint}>
                      每行字数。行太长会看得累，太短会显得碎。
                    </div>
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
                <div className={styles.field}>
                  <div className={styles.fieldCopy}>
                    <div className={styles.label}>正文字体</div>
                    <div className={styles.hint}>
                      正文与标题的衬线字体。留空使用系统默认。
                    </div>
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
                    <div className={styles.hint}>
                      链接与当前块标记的颜色。留空使用朱砂。
                    </div>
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
                    <div className={styles.hint}>
                      为正文段落首行缩进 2em（中文排版惯例）。
                    </div>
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
              </div>
            </>
          ) : (
            <>
              <h3 className={styles.heading}>关于</h3>
              <dl className={styles.about}>
                <div className={styles.aboutRow}>
                  <dt>名称</dt>
                  <dd>Iris</dd>
                </div>
                <div className={styles.aboutRow}>
                  <dt>版本</dt>
                  <dd data-testid="about-version">{version || "—"}</dd>
                </div>
                <div className={styles.aboutRow}>
                  <dt>构建</dt>
                  <dd data-testid="about-build">
                    {build || "—"}
                    {platform ? ` · ${platform}` : ""}
                  </dd>
                </div>
              </dl>
              <p className={styles.note}>
                文件是唯一真相，索引是可丢弃缓存。设置只保存在本机应用偏好中，不写入
                vault。
              </p>
            </>
          )}

        </section>
      </div>
    </Modal>
  );
}
