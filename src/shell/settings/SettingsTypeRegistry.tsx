// 设置 · 文件与库 · 类型注册表只读分组（v0.16.7）。
// 数据与加载态由 App 注入：typesGet() 的快照、错误与 typesLoaded / typesMalformed。
// 本组件不 invoke、不读写 iris.yaml，也不提供任何编辑入口。
// 四态：读取中 / malformed（INVALID_REGISTRY）/ 其他读取失败 / 成功（空注册表时给出
// 一句「此库没有类型注册表」，并说明 iris.yaml 缺失或未声明 types）。

import type { SettingsPanelProps } from "../SettingsPanel";
import styles from "../SettingsPanel.module.css";

type SettingsTypeRegistryProps = Pick<
  SettingsPanelProps,
  "hasVault" | "types" | "typesError" | "typesLoaded" | "typesMalformed"
>;

export function SettingsTypeRegistry({
  hasVault = false,
  types = null,
  typesError = null,
  typesLoaded = false,
  typesMalformed = false,
}: SettingsTypeRegistryProps) {
  if (!hasVault) return null;

  const typeEntries = types ? Object.entries(types.types) : [];
  const dialectText =
    types?.dialect === null || types?.dialect === undefined
      ? "未声明"
      : String(types.dialect);

  return (
    <div className={styles.group} data-settings-group="type-registry">
      <div className={styles.groupHead}>类型注册表</div>

      {!typesLoaded ? (
        <p className={styles.hint} data-testid="types-loading">
          正在读取类型注册表…
        </p>
      ) : typesMalformed ? (
        <p className={styles.error} role="alert" data-testid="types-error">
          {"iris.yaml 无法解析：类型注册表不可用。请修正 iris.yaml 后重新打开。"}
        </p>
      ) : typesError ? (
        <p className={styles.error} role="alert" data-testid="types-error">
          {`无法读取类型注册表：${typesError}`}
        </p>
      ) : (
        <>
          <div className={styles.field}>
            <div className={styles.fieldCopy}>
              <div className={styles.label}>方言版本（dialect）</div>
              <div className={styles.hint}>
                iris.yaml 的 dialect；未声明时显示「未声明」。
              </div>
            </div>
            <output
              className={styles.value}
              data-testid="types-dialect"
              aria-label="方言版本"
            >
              {dialectText}
            </output>
          </div>

          {typeEntries.length > 0 ? (
            <ul className={styles.typeList}>
              {typeEntries.map(([name, def]) => {
                if (!def) return null;
                return (
                  <li
                    key={name}
                    className={styles.typeItem}
                    data-settings-type={name}
                  >
                    <div className={styles.typeName}>{name}</div>
                    <ul className={styles.typeProps}>
                      {def.property_order.map((key) => {
                        const prop = def.properties[key];
                        const type = prop?.type ?? "unknown";
                        const label = prop?.label ?? key;
                        const options = prop?.options ?? [];
                        return (
                          <li
                            key={key}
                            className={styles.typePropRow}
                            data-settings-type-prop={key}
                          >
                            <div className={styles.typePropHead}>
                              <span className={styles.typePropLabel}>{label}</span>
                              {label !== key && (
                                <code className={styles.typePropKey}>{key}</code>
                              )}
                              <span className={styles.typePropType}>{type}</span>
                            </div>
                            {options.length > 0 && (
                              <span className={styles.typePropOptions}>
                                可选：{options.join("、")}
                              </span>
                            )}
                          </li>
                        );
                      })}
                    </ul>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p className={styles.hint} data-testid="types-empty">
              此库没有类型注册表：iris.yaml 缺失或未声明 types。
            </p>
          )}

          {types && types.warnings.length > 0 && (
            <div className={styles.typeWarnings} data-testid="types-warnings">
              <div className={styles.typeWarningsHead}>警告</div>
              <ul className={styles.typeWarningList}>
                {types.warnings.map((warning, index) => (
                  <li key={index}>{warning}</li>
                ))}
              </ul>
            </div>
          )}
        </>
      )}
    </div>
  );
}
