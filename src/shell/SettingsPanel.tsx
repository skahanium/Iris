// 设置面板薄壳（M2 S1，spec §3.5 / 设计屏 6）。
// 外观五项（v0.8.0 起，spec §3.5）：主题深浅、正文字号、正文栏宽、章节编号（开关，默认关）、关于；
// 偏好为应用级，不写 vault。
// M6-8H：新增「插件」页签——宿主管理面的入口（`docs/plugins.md` §5），启停 / 授权 / 撤权 /
// 状态 + 安全模式的两个入口。面板仍是薄壳：数据与动作都由 App 注入，这里不 invoke、不自建准入结论。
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
import type { Capability } from "../ipc/bindings/Capability";
import type { PluginListEntry } from "../ipc/bindings/PluginListEntry";
import type { PluginSafeModeState } from "../ipc/bindings/PluginSafeModeState";
import styles from "./SettingsPanel.module.css";

/** 能力 wire 名 → 用户可读标签（wire 名仍作等宽副行，便于与 manifest / 授权文件对账）。 */
const CAPABILITY_LABELS: Record<Capability, string> = {
  "fs-read": "读取文件",
  "fs-write": "写入文件",
  network: "访问网络",
  "ui:slot": "状态栏插槽",
  "editor:decorate": "围栏渲染",
  "secure-storage": "密钥存储",
};

export interface SettingsPanelProps {
  open: boolean;
  prefs: Appearance;
  version: string;
  build: string;
  platform: string;
  /** 偏好读取/写入失败的提示；null 表示正常。 */
  error: string | null;
  onChange: (patch: Partial<Appearance>) => void;
  /** 启动时自动打开上次的库（应用级偏好，默认开启）。 */
  autoOpenLastVault?: boolean;
  onAutoOpenLastVaultChange?: (value: boolean) => void;
  onClose: () => void;
  onMarker?: (step: string, data?: unknown) => void;
  /** M6-8H：插件管理（宿主管理面）。缺省视为未开库、无插件。 */
  plugins?: PluginListEntry[];
  /** 列表是否已拉取过（未拉取时显示读取中，而不是「没有插件」）。 */
  pluginsLoaded?: boolean;
  pluginsError?: string | null;
  hasVault?: boolean;
  /** 安全模式状态；null 表示尚未拉到（入口仍可用，按「未挂起」呈现）。 */
  safeMode?: PluginSafeModeState | null;
  onSetPluginEnabled?: (pluginId: string, enabled: boolean) => void;
  onGrantPlugin?: (pluginId: string, capability: Capability) => void;
  onRevokePlugin?: (pluginId: string, capability: Capability) => void;
  onSetNextSafeMode?: (enabled: boolean) => void;
  onUnloadAllPlugins?: () => void;
}

type Tab = "appearance" | "plugins" | "about";

export function SettingsPanel({
  open,
  prefs,
  version,
  build,
  platform,
  error,
  onChange,
  autoOpenLastVault = true,
  onAutoOpenLastVaultChange,
  onClose,
  onMarker,
  plugins = [],
  pluginsLoaded = false,
  pluginsError = null,
  hasVault = false,
  safeMode = null,
  onSetPluginEnabled,
  onGrantPlugin,
  onRevokePlugin,
  onSetNextSafeMode,
  onUnloadAllPlugins,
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

  const setAutoOpenLastVault = (on: boolean) => {
    if (on === autoOpenLastVault) return;
    onAutoOpenLastVaultChange?.(on);
    onMarker?.("settings_auto_open_last_vault", { value: on });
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
            aria-current={tab === "plugins" ? "page" : undefined}
            data-settings-control="nav-plugins"
            onClick={() => setTab("plugins")}
          >
            插件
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

              <div className={styles.group}>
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
          ) : tab === "plugins" ? (
            <>
              <h3 className={styles.heading}>插件</h3>

              {safeMode?.active && (
                <p className={styles.banner} role="status">
                  当前处于安全模式：插件不加载、不执行、不贡献。
                  {safeMode.nextLaunch ? "已设置下次启动仍以安全模式启动。" : ""}
                </p>
              )}

              {pluginsError && (
                <p className={styles.error} role="alert">
                  {pluginsError}
                </p>
              )}

              {!hasVault ? (
                <p className={styles.note}>打开 vault 后可管理插件。</p>
              ) : !pluginsLoaded ? (
                <p className={styles.note}>正在读取插件列表…</p>
              ) : plugins.length === 0 ? (
                <p className={styles.note}>此 vault 没有插件。</p>
              ) : (
                <div className={styles.group}>
                  <div className={styles.groupHead}>已发现的插件</div>
                  {plugins.map((plugin) => (
                    <div
                      key={plugin.pluginId}
                      className={styles.plugin}
                      data-plugin-id={plugin.pluginId}
                    >
                      <div className={styles.pluginHead}>
                        <div className={styles.fieldCopy}>
                          <div className={styles.pluginId}>{plugin.pluginId}</div>
                          <div className={styles.hint}>
                            {plugin.admitted
                              ? plugin.enabled
                                ? "已启用 · 已准入"
                                : "已停用 · 已准入"
                              : `未准入：${plugin.refusal ?? "manifest 无效"}`}
                          </div>
                        </div>
                        {plugin.admitted && (
                          <button
                            type="button"
                            role="switch"
                            aria-checked={plugin.enabled}
                            aria-label={`启用 ${plugin.pluginId}`}
                            className={styles.switch}
                            data-settings-control={`plugin-enabled-${plugin.pluginId}`}
                            onClick={() =>
                              onSetPluginEnabled?.(plugin.pluginId, !plugin.enabled)
                            }
                          >
                            <span className={styles.switchTrack} aria-hidden="true">
                              <span className={styles.switchKnob} />
                            </span>
                          </button>
                        )}
                      </div>
                      {plugin.admitted && plugin.declared.length > 0 && (
                        <ul className={styles.capList}>
                          {plugin.declared.map((capability) => {
                            const granted = plugin.granted.includes(capability);
                            const effective = plugin.effective.includes(capability);
                            return (
                              <li key={capability} className={styles.capRow}>
                                <span className={styles.capLabel}>
                                  {CAPABILITY_LABELS[capability] ?? capability}
                                  <span className={styles.capWire}>{capability}</span>
                                </span>
                                <span className={styles.capState}>
                                  {granted
                                    ? effective
                                      ? "已授权 · 生效"
                                      : "已授权 · 未生效（插件已停用）"
                                    : "未授权"}
                                </span>
                                <button
                                  type="button"
                                  className={styles.action}
                                  data-settings-control={`plugin-${
                                    granted ? "revoke" : "grant"
                                  }-${plugin.pluginId}-${capability}`}
                                  onClick={() =>
                                    granted
                                      ? onRevokePlugin?.(plugin.pluginId, capability)
                                      : onGrantPlugin?.(plugin.pluginId, capability)
                                  }
                                >
                                  {granted ? "撤销" : "授权"}
                                </button>
                              </li>
                            );
                          })}
                        </ul>
                      )}
                    </div>
                  ))}
                </div>
              )}

              <div className={styles.group}>
                <div className={styles.groupHead}>安全模式</div>
                <div className={styles.field}>
                  <div className={styles.fieldCopy}>
                    <div className={styles.label}>下次以安全模式启动</div>
                    <div className={styles.hint}>
                      下次启动不加载任何插件；不改写启用状态。
                    </div>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={safeMode?.nextLaunch ?? false}
                    aria-label="下次以安全模式启动"
                    className={styles.switch}
                    data-settings-control="safe-mode-next-launch"
                    onClick={() => onSetNextSafeMode?.(!(safeMode?.nextLaunch ?? false))}
                  >
                    <span className={styles.switchTrack} aria-hidden="true">
                      <span className={styles.switchKnob} />
                    </span>
                  </button>
                </div>
                <div className={styles.field}>
                  <div className={styles.fieldCopy}>
                    <div className={styles.label}>立即卸载全部</div>
                    <div className={styles.hint}>
                      停用全部插件并清空本库的插件密钥；启用状态与授权不变，本次会话不再加载插件。
                    </div>
                  </div>
                  <button
                    type="button"
                    className={styles.action}
                    data-settings-control="safe-mode-unload-all"
                    onClick={() => onUnloadAllPlugins?.()}
                  >
                    立即卸载全部
                  </button>
                </div>
              </div>

              <p className={styles.note}>
                插件是可选能力：零插件时 Iris 完整可用。启用不等于授权，能力逐项授权、随时可撤销。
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

        </section>
      </div>
    </Modal>
  );
}
