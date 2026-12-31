// 最外层错误边界：界面渲染异常时给出可恢复路径，而不是整窗空白。
// 只清理界面偏好；不触碰 vault、文档或 .iris。

import { Component } from "react";
import type { ErrorInfo, ReactNode } from "react";
import { clearUiPrefs } from "./prefs";
import { reloadPage } from "./reload";
import { Button } from "./components/Button";
import styles from "./AppErrorBoundary.module.css";

interface Props {
  children: ReactNode;
}

interface State {
  error: Error | null;
}

export class AppErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    // 不引入 console 业务输出；保留给开发诊断。
    if (import.meta.env.DEV) {
      console.error("Iris UI error", error, info.componentStack);
    }
  }

  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className={styles.fallback} role="alert">
        <h1 className={styles.title}>界面暂时无法渲染</h1>
        <p className={styles.hint}>
          这通常是界面偏好的旧数据或一次渲染异常导致的。清除界面偏好不会修改你的
          库或文档。
        </p>
        <pre className={styles.detail}>{this.state.error.message}</pre>
        <div className={styles.actions}>
          <Button
            variant="primary"
            onClick={() => {
              clearUiPrefs();
              reloadPage();
            }}
          >
            清除界面偏好并重载
          </Button>
        </div>
      </div>
    );
  }
}
