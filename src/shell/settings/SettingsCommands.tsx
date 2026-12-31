// 设置 · 命令与快捷键页签（v0.16.5）。
// 只读展示 command_list 的原始宿主命令：按 groupCommands 分组（复用面板模型，不复制
// GROUP_ORDER），每条显示标题、说明、等宽 ID 与注册表快捷键（shortcutLabel 按平台符号化）。
// 不执行命令、不改快捷键、不显示 milestone；插件贡献的命令不列出（与命令面板同口径），
// 命令面板（⌘K）等宿主界面快捷键不在注册表内，需页内注明，避免被当成「全部快捷键」。
// 纯展示：不 invoke、不自建数据源；清单由 App 注入，null 表示尚未读取。

import type { SettingsPanelProps } from "../SettingsPanel";
import { groupCommands } from "../commandPaletteModel";
import { shortcutLabel } from "../shortcutLabel";
import { pageSearchItem, type SettingsSearchItem } from "./search";
import styles from "../SettingsPanel.module.css";

type SettingsCommandsProps = Pick<SettingsPanelProps, "commands">;

/** 命令与快捷键只读页签：只有页签入口，不逐条索引宿主命令。 */
export function commandsSearchItems(): SettingsSearchItem[] {
  return [pageSearchItem("commands", "只读宿主命令与快捷键清单。")];
}

export function SettingsCommands({ commands = null }: SettingsCommandsProps) {
  const hostCommands =
    commands === null
      ? null
      : commands.filter((command) => command.origin !== "plugin");
  const groups = hostCommands === null ? [] : groupCommands(hostCommands);

  return (
    <div data-testid="settings-commands-tab">
      <h3 className={styles.heading}>命令与快捷键</h3>
      <p className={styles.note}>
        {"清单按当前上下文过滤：未开库、无活动文档或无未保存修改时，相应命令不出现。本页只读，不执行命令、不修改快捷键。插件贡献的命令不在此列；命令面板（⌘K）等宿主界面快捷键不在命令注册表内。"}
      </p>
      {commands === null ? (
        <p className={styles.note}>正在读取命令清单…</p>
      ) : groups.length === 0 ? (
        <p className={styles.note}>当前上下文中没有可列出的宿主命令。</p>
      ) : (
        <div className={styles.commandGroups} data-testid="settings-commands">
          {groups.map((group) => (
            <div
              key={group.key}
              className={styles.group}
              data-settings-group={`commands-${group.key}`}
            >
              <div className={styles.commandGroupHead}>
                <span>{group.label}</span>
                <span className={styles.commandGroupCount}>
                  {group.items.length}
                </span>
              </div>
              <ul className={styles.commandList}>
                {group.items.map((command) => (
                  <li
                    key={command.id}
                    className={styles.commandItem}
                    data-settings-command-id={command.id}
                  >
                    <div className={styles.commandHead}>
                      <span className={styles.commandTitle}>
                        {command.title}
                      </span>
                      {command.shortcut && (
                        <kbd className={styles.commandShortcut}>
                          {shortcutLabel(command.shortcut)}
                        </kbd>
                      )}
                    </div>
                    {command.description && (
                      <span className={styles.commandDescription}>
                        {command.description}
                      </span>
                    )}
                    <code className={styles.commandId}>{command.id}</code>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
