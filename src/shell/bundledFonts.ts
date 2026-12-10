// 随包字体注册（v0.11.4）。
//
// **为什么不用 `index.html` 的 `@font-face`**：Tauri 的 asset 协议把 URL path **直接当
// 文件系统路径**用——tauri 2.12.7 `src/protocol/asset.rs::get_response` 是
// `request.uri().path()` 去前导 `/` → percent-decode → `SafePathBuf::new` →
// `scope.is_allowed` → `File::open`，**没有资源目录解析**。所以
// `asset://localhost/fonts/NotoSerifSC-VF.ttf` 会按**进程 CWD** 解析成
// `fonts/NotoSerifSC-VF.ttf`：Finder 启动的 .app 的 CWD 是 `/`、dev 下是仓库根，两处
// 都 404；而 `font-display: swap` + CSS 回退链让这个失败**没有任何可见信号**。
//
// 正确做法是运行时解析资源目录的绝对路径再转 asset URL——本仓既有且已验证的约定：
// `src-tauri/src/ipc.rs::asset_url` 返回绝对路径、`src/editor/longformViews.ts:560` 用
// `convertFileSrc`。scope 用 `$RESOURCE/fonts/**`：tauri 在 `scope::fs::Scope::new` 里
// 对每条 scope 调 `manager.path().parse()`，会展开 `$RESOURCE` 变量（tauri-utils
// `config.rs` 的路径变量清单）。
//
// 族名必须与 `src/design/tokens.css` 的 `--font-*` 栈**逐字一致**——由
// `scripts/check-design-consistency.sh` 规则 27 断言。v0.11.0 的实现把栈写成
// `Noto Serif CJK SC`，而随包文件与 `typst-template.typ` 都是 `Noto Serif SC`，
// 两个族名都不在栈里，随包字体在屏内零消费。

import { convertFileSrc } from "@tauri-apps/api/core";
import { resourceDir } from "@tauri-apps/api/path";

/**
 * **屏内**注册的随包字体：族名必须出现在 `tokens.css` 的某个 `--font-*` 栈里（规则 27）。
 *
 * 只有衬线一款：spec §3.5「字体栈」写明「界面用系统字体栈……**正文与标题用衬线**」，所以
 * 随包的 `NotoSansSC-VF.ttf` 是**导出依赖**（`typst-template.typ` 的第二选择），不是屏内
 * 依赖——注册它既无消费者（规则 27 会拦），又会把界面字体从 PingFang SC 换成 Noto Sans SC。
 */
export const BUNDLED_FONTS: readonly { family: string; file: string }[] = [
  { family: "Noto Serif SC", file: "NotoSerifSC-VF.ttf" },
];

let started = false;

/**
 * 启动时注册随包字体。
 *
 * 失败一律静默回退到 CSS 回退链（与 `font-display: swap` 同语义）：dev 下
 * `resourceDir()` 指向的目录没有随包资源（`bundle.resources` 只作用于打包产物），
 * 非 Tauri 环境（vitest / 视觉回归 mock）连 `resourceDir()` 都没有——两者都不该阻塞
 * 启动，也不该把异常抛进组件树。
 */
export async function registerBundledFonts(): Promise<void> {
  if (started) return;
  started = true;
  let dir: string;
  try {
    dir = await resourceDir();
  } catch {
    return;
  }
  const base = dir.replace(/[\\/]+$/, "");
  await Promise.all(
    BUNDLED_FONTS.map(async ({ family, file }) => {
      try {
        const face = new FontFace(family, `url(${convertFileSrc(`${base}/fonts/${file}`)})`);
        await face.load();
        document.fonts.add(face);
      } catch (e) {
        console.warn(`随包字体 ${family}（${file}）加载失败，回退到系统衬线`, e);
      }
    }),
  );
}
