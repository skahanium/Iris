// 设置 · 关于页签（v0.16.1 拆分）：版本 / 构建只读信息。

import type { SettingsPanelProps } from "../SettingsPanel";
import styles from "../SettingsPanel.module.css";

type SettingsAboutProps = Pick<SettingsPanelProps, "version" | "build" | "platform">;

export function SettingsAbout({ version, build, platform }: SettingsAboutProps) {
  return (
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
        文件是唯一真相，索引是可丢弃缓存。设置只保存在本机应用偏好中，不写入 vault。
      </p>
    </>
  );
}
