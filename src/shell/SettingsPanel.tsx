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
  const stepFont = (delta: number) => {
    const fontSize = Math.min(
      Math.max(prefs.fontSize + delta, FONT_SIZE_MIN),
      FONT_SIZE_MAX,
    );
    if (fontSize === prefs.fontSize) return;
    onChange({ fontSize });
    onMarker?.("settings_font_size", { fontSize });
  };
  const stepWidth = (delta: number) => {
    const contentWidth = Math.min(
      Math.max(prefs.contentWidth + delta, CONTENT_WIDTH_MIN),
      CONTENT_WIDTH_MAX,
    );
    if (contentWidth === prefs.contentWidth) return;
    onChange({ contentWidth });
    onMarker?.("settings_content_width", { contentWidth });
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

              <div className={styles.row}>
                <div className={styles.copy}>
                  <div className={styles.label}>主题</div>
                  <div className={styles.hint}>
                    跟随系统会按 macOS / Windows 的深浅设置切换；也可以固定为浅色或深色。
                  </div>
                </div>
                <div className={styles.segmented} role="group" aria-label="主题">
                  <button
                    type="button"
                    className={styles.segment}
                    aria-pressed={prefs.theme === "system"}
                    data-settings-control="theme-system"
                    onClick={() => setTheme("system")}
                  >
                    跟随系统
                  </button>
                  <button
                    type="button"
                    className={styles.segment}
                    aria-pressed={prefs.theme === "light"}
                    data-settings-control="theme-light"
                    onClick={() => setTheme("light")}
                  >
                    浅色
                  </button>
                  <button
                    type="button"
                    className={styles.segment}
                    aria-pressed={prefs.theme === "dark"}
                    data-settings-control="theme-dark"
                    onClick={() => setTheme("dark")}
                  >
                    深色
                  </button>
                </div>
              </div>

              <div className={styles.row}>
                <div className={styles.copy}>
                  <div className={styles.label}>正文字号</div>
                  <div className={styles.hint}>
                    调大调小正文文字。默认 17 号，适合多数屏幕。
                  </div>
                </div>
                <div
                  className={styles.stepper}
                  role="group"
                  aria-label="正文字号"
                >
                  <button
                    type="button"
                    className={styles.stepButton}
                    aria-label="减小正文字号"
                    data-settings-control="font-minus"
                    disabled={prefs.fontSize <= FONT_SIZE_MIN}
                    onClick={() => stepFont(-1)}
                  >
                    −
                  </button>
                  <output
                    className={styles.value}
                    aria-live="polite"
                    data-testid="font-size-value"
                  >
                    {prefs.fontSize} px
                  </output>
                  <button
                    type="button"
                    className={styles.stepButton}
                    aria-label="增大正文字号"
                    data-settings-control="font-plus"
                    disabled={prefs.fontSize >= FONT_SIZE_MAX}
                    onClick={() => stepFont(1)}
                  >
                    +
                  </button>
                </div>
              </div>

              <div className={styles.row}>
                <div className={styles.copy}>
                  <div className={styles.label}>正文栏宽</div>
                  <div className={styles.hint}>
                    每行放多少字。行太长会看得累，太短会显得碎。
                  </div>
                </div>
                <div
                  className={styles.stepper}
                  role="group"
                  aria-label="正文栏宽"
                >
                  <button
                    type="button"
                    className={styles.stepButton}
                    aria-label="减小正文栏宽"
                    data-settings-control="width-minus"
                    disabled={prefs.contentWidth <= CONTENT_WIDTH_MIN}
                    onClick={() => stepWidth(-1)}
                  >
                    −
                  </button>
                  <output
                    className={styles.value}
                    aria-live="polite"
                    data-testid="content-width-value"
                  >
                    {prefs.contentWidth} 字
                  </output>
                  <button
                    type="button"
                    className={styles.stepButton}
                    aria-label="增大正文栏宽"
                    data-settings-control="width-plus"
                    disabled={prefs.contentWidth >= CONTENT_WIDTH_MAX}
                    onClick={() => stepWidth(1)}
                  >
                    +
                  </button>
                </div>
              </div>

              <div className={styles.row}>
                <div className={styles.copy}>
                  <div className={styles.label}>章节编号</div>
                  <div className={styles.hint}>
                    开启后为 H1–H3 标题自动编号（1 / 1.1 / 1.1.1）。默认关闭；图/表题注编号不受影响。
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
                  <span className={styles.switchState}>
                    {prefs.headingNumbering ? "已开启" : "已关闭"}
                  </span>
                </button>
              </div>

              <p className={styles.note}>
                字体与段首缩进暂不可调。主题深浅、正文字号、正文栏宽与章节编号会立即生效。
              </p>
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

          <p className={styles.escHint}>按 Esc 关闭</p>
        </section>
      </div>
    </Modal>
  );
}
