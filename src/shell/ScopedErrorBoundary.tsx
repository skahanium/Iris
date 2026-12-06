// 局部错误边界：把渲染异常限制在一个区域（文件栏 / 右侧面板）内。
//
// 此前只有应用级 AppErrorBoundary：属性面板一个渲染错误会把**整个应用**——
// 含正在编辑的文档——替换成全屏错误页，唯一动作是「清除界面偏好并重载」。
// 对笔记应用来说这是最不该发生的失败模式。局部边界让异常只影响出错的那一栏，
// 编辑器与未保存缓冲保持原样；应用级边界仍是最后防线。

import { Component } from "react";
import type { ErrorInfo, ReactNode } from "react";
import styles from "./ScopedErrorBoundary.module.css";

interface Props {
  /** 区域名，用于提示文案（如「右侧面板」）。 */
  label: string;
  children: ReactNode;
}

interface State {
  error: Error | null;
}

export class ScopedErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    // 不引入 console 业务输出；保留给开发诊断。
    if (import.meta.env.DEV) {
      console.error(`Iris ${this.props.label} error`, error, info.componentStack);
    }
  }

  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className={styles.fallback} role="alert">
        <p className={styles.title}>{this.props.label}暂时无法显示</p>
        <p className={styles.hint}>
          文档与数据未受影响，重试即可继续。
        </p>
        <pre className={styles.detail}>{this.state.error.message}</pre>
        <button
          type="button"
          className={styles.retry}
          onClick={() => this.setState({ error: null })}
        >
          重试
        </button>
      </div>
    );
  }
}
