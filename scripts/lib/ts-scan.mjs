#!/usr/bin/env node
// 边界检查用轻量 TS 扫描器（v0.12.18 B7a 复核修复；v0.12.20 WP1 加固）。
//
// R4/R6/R7 的判据此前靠逐行 grep：注释/字符串里的 `from`/`gfmParser` 会误报，
// 多行 `import type { … } from` 与 `import { type X }` 又会被当成值依赖漏判，
// 正则字面量/JSX 文本里的文本也会混进扫描结果。这里用 TypeScript 的语法树
// 做一次只读扫描，输出制表符分隔的记录，策略（白名单/层级）仍留在 shell 里：
//
//   I  abs  rel  line  spec      resolvedRel  typeOnly   import / export / require 源
//   G  abs  rel  line                                  `gfmParser` 标识符
//   P  abs  rel  line  call                            语法树 / 解析调用入口
//   U  abs  rel  line  detail                          不可解析的依赖（非字面量动态 import / require）
//   L  abs  rel  line  call                            `@lezer/*` parser 构造（import parser / configure）
//   X  abs  rel  line  detail                          parser / parse 函数再导出或别名
//
// 扫描面：.ts/.tsx/.mts/.cts/.js/.jsx/.mjs/.cjs；跳过 __tests__ 与构建产物目录。
// 这不是业务代码，不参与构建；依赖仓库已钉住的 typescript devDependency。
import { readdirSync, readFileSync } from "node:fs";
import { join, posix, relative, resolve } from "node:path";
import ts from "typescript";

const root = resolve(process.argv[2] ?? ".");
const files = [];
const SKIP_DIRS = new Set(["__tests__", "node_modules", ".git", "dist", "target"]);
const SOURCE_EXT = /\.(ts|tsx|mts|cts|js|jsx|mjs|cjs)$/;

function walk(dir) {
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  entries.sort((a, b) => a.name.localeCompare(b.name));
  for (const entry of entries) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!SKIP_DIRS.has(entry.name)) walk(full);
    } else if (SOURCE_EXT.test(entry.name)) {
      files.push(full);
    }
  }
}

walk(root);

const out = [];
const posixAbs = (p) => p.replace(/\\/g, "/");
const clean = (s) => String(s).replace(/[\t\r\n]+/g, " ");

function emit(...parts) {
  out.push(parts.map(clean).join("\t"));
}

function lineOf(sourceFile, node) {
  return sourceFile.getLineAndCharacterOfPosition(node.getStart(sourceFile)).line + 1;
}

function importTypeOnly(node) {
  const clause = node.importClause;
  if (!clause) return false; // side-effect import
  if (clause.isTypeOnly) return true;
  if (clause.name) return false; // default import 是值
  const bindings = clause.namedBindings;
  if (bindings && ts.isNamedImports(bindings) && bindings.elements.length > 0) {
    return bindings.elements.every((element) => element.isTypeOnly);
  }
  return false;
}

function exportTypeOnly(node) {
  if (node.isTypeOnly) return true;
  const clause = node.exportClause;
  if (clause && ts.isNamedExports(clause) && clause.elements.length > 0) {
    return clause.elements.every((element) => element.isTypeOnly);
  }
  return false;
}

function emitImport(sourceFile, abs, rel, node, specifier, typeOnly) {
  let resolved = specifier;
  if (specifier.startsWith(".")) {
    resolved = posix.normalize(posix.join(posix.dirname(rel), specifier));
  }
  emit("I", abs, rel, lineOf(sourceFile, node), specifier, resolved, typeOnly ? "1" : "0");
}

function scriptKindOf(file) {
  if (/\.tsx$/i.test(file)) return ts.ScriptKind.TSX;
  if (/\.jsx$/i.test(file)) return ts.ScriptKind.JSX;
  if (/\.(js|mjs|cjs)$/i.test(file)) return ts.ScriptKind.JS;
  return ts.ScriptKind.TS;
}

// 解析器/语法树相关的语义符号（供别名追踪与再导出检测共用）。
const PARSER_SYMBOLS = new Set([
  "gfmParser",
  "syntaxTree",
  "ensureSyntaxTree",
  "lezerParser",
  "parseFn",
]);
const PARSER_EXPORT_NAMES = new Set([
  "gfmParser",
  "parser",
  "syntaxTree",
  "ensureSyntaxTree",
  "parse",
]);

for (const file of files) {
  const text = readFileSync(file, "utf8");
  const abs = posixAbs(file);
  const rel = relative(root, file).replace(/\\/g, "/");
  const sourceFile = ts.createSourceFile(
    file,
    text,
    ts.ScriptTarget.Latest,
    true,
    scriptKindOf(file),
  );

  // 局部名 -> 语义符号；以及局部名 -> 模块说明符（namespace import / require 别名）。
  const symbols = new Map();
  const moduleBindings = new Map();

  const symbolOfIdentifier = (name) => {
    if (name === "gfmParser") return "gfmParser";
    if (name === "syntaxTree" || name === "ensureSyntaxTree") return name;
    const sym = symbols.get(name);
    return sym ?? null;
  };

  const isGfmParserExpr = (expr) =>
    ts.isIdentifier(expr) && (expr.text === "gfmParser" || symbols.get(expr.text) === "gfmParser");

  const requireLiteralSpec = (expr) => {
    if (
      expr &&
      ts.isCallExpression(expr) &&
      ts.isIdentifier(expr.expression) &&
      expr.expression.text === "require"
    ) {
      const arg = expr.arguments[0];
      if (arg && ts.isStringLiteralLike(arg)) return arg.text;
    }
    return null;
  };

  const registerImportedName = (local, imported) => {
    if (!local) return;
    if (imported === "parser") symbols.set(local, "lezerParser");
    else if (imported === "gfmParser") symbols.set(local, "gfmParser");
    else if (imported === "syntaxTree" || imported === "ensureSyntaxTree") {
      symbols.set(local, imported);
    }
  };

  const symbolOfExpression = (expr) => {
    if (!expr) return null;
    if (ts.isIdentifier(expr)) return symbolOfIdentifier(expr.text);
    if (ts.isPropertyAccessExpression(expr)) {
      const name = expr.name.text;
      if (
        name === "parse" &&
        (isGfmParserExpr(expr.expression) || isLezerParserExpr(expr.expression))
      ) {
        return "parseFn";
      }
      if (name === "parser" && isLezerParserExpr(expr)) return "lezerParser";
      if (name === "syntaxTree" || name === "ensureSyntaxTree") return name;
      return null;
    }
    if (ts.isCallExpression(expr)) {
      if (ts.isPropertyAccessExpression(expr.expression)) {
        const callee = expr.expression;
        if (callee.name.text === "configure" && isLezerParserExpr(callee.expression)) {
          return "lezerParser";
        }
        if (callee.name.text === "bind") {
          const bound = symbolOfExpression(callee.expression);
          if (bound === "parseFn" || bound === "gfmParser") return "parseFn";
        }
      }
      return null;
    }
    return null;
  };

  const isLezerParserExpr = (expr) => {
    if (!expr) return false;
    if (ts.isIdentifier(expr)) {
      // gfmParser 也是 parser 实例；configure 调用不应在 ir.ts 之外出现。
      if (expr.text === "gfmParser") return true;
      if (symbols.get(expr.text) === "lezerParser") return true;
      // `parser` / `baseParser` / `cellParser` 之类的命名兜底（即使导入别名未追踪到）。
      return /(?:^|[A-Za-z0-9_])[Pp]arser$/.test(expr.text) && expr.text !== "markdownParser";
    }
    if (ts.isPropertyAccessExpression(expr)) {
      if (expr.name.text === "parser") {
        const base = expr.expression;
        if (ts.isIdentifier(base)) {
          const spec = moduleBindings.get(base.text);
          if (spec && spec.startsWith("@lezer/")) return true;
        }
        if (
          ts.isCallExpression(base) &&
          (requireLiteralSpec(base) ?? "").startsWith("@lezer/")
        ) {
          return true;
        }
      }
      if (expr.name.text === "configure") return isLezerParserExpr(expr.expression);
      return false;
    }
    if (ts.isCallExpression(expr)) {
      if (
        ts.isPropertyAccessExpression(expr.expression) &&
        expr.expression.name.text === "configure"
      ) {
        return isLezerParserExpr(expr.expression.expression);
      }
    }
    return false;
  };

  // —— 第一遍：收集导入绑定 / namespace / require 解构 ——
  for (const stmt of sourceFile.statements) {
    if (
      ts.isImportDeclaration(stmt) &&
      stmt.moduleSpecifier &&
      ts.isStringLiteral(stmt.moduleSpecifier)
    ) {
      const spec = stmt.moduleSpecifier.text;
      const clause = stmt.importClause;
      if (clause && clause.namedBindings) {
        const bindings = clause.namedBindings;
        if (ts.isNamedImports(bindings)) {
          for (const el of bindings.elements) {
            const imported = el.propertyName ? el.propertyName.text : el.name.text;
            registerImportedName(el.name.text, imported);
          }
        } else if (ts.isNamespaceImport(bindings)) {
          moduleBindings.set(bindings.name.text, spec);
        }
      }
    } else if (ts.isImportEqualsDeclaration(stmt)) {
      const ref = stmt.moduleReference;
      if (ts.isExternalModuleReference(ref) && ref.expression && ts.isStringLiteralLike(ref.expression)) {
        moduleBindings.set(stmt.name.text, ref.expression.text);
      }
    } else if (ts.isVariableStatement(stmt)) {
      for (const decl of stmt.declarationList.declarations) {
        const spec = requireLiteralSpec(decl.initializer);
        if (!spec) continue;
        if (ts.isIdentifier(decl.name)) {
          moduleBindings.set(decl.name.text, spec);
        } else if (ts.isObjectBindingPattern(decl.name)) {
          for (const el of decl.name.elements) {
            if (el.dotDotDotToken) continue;
            const local = ts.isIdentifier(el.name) ? el.name.text : null;
            const imported =
              el.propertyName && (ts.isIdentifier(el.propertyName) || ts.isStringLiteral(el.propertyName))
                ? el.propertyName.text
                : local;
            registerImportedName(local, imported);
          }
        }
      }
    }
  }

  // —— 第二遍：简单局部别名（const st = syntaxTree / const p = gfmParser.parse / require("...")） ——
  const collectAliases = (node) => {
    if (ts.isVariableDeclaration(node) && node.initializer) {
      if (ts.isIdentifier(node.name)) {
        const spec = requireLiteralSpec(node.initializer);
        if (spec) moduleBindings.set(node.name.text, spec);
        const sym = symbolOfExpression(node.initializer);
        if (sym) symbols.set(node.name.text, sym);
      } else if (ts.isObjectBindingPattern(node.name)) {
        const spec =
          requireLiteralSpec(node.initializer) ??
          (ts.isIdentifier(node.initializer)
            ? moduleBindings.get(node.initializer.text) ?? null
            : null);
        if (spec) {
          for (const el of node.name.elements) {
            if (el.dotDotDotToken) continue;
            const local = ts.isIdentifier(el.name) ? el.name.text : null;
            const imported =
              el.propertyName && (ts.isIdentifier(el.propertyName) || ts.isStringLiteral(el.propertyName))
                ? el.propertyName.text
                : local;
            registerImportedName(local, imported);
          }
        }
      }
    }
    ts.forEachChild(node, collectAliases);
  };
  collectAliases(sourceFile);

  const hasExportModifier = (node) =>
    Boolean(
      node.modifiers &&
        node.modifiers.some((m) => m.kind === ts.SyntaxKind.ExportKeyword),
    );

  const containsParserReference = (node) => {
    let found = false;
    const scan = (n) => {
      if (found) return;
      if (ts.isIdentifier(n)) {
        const sym = symbolOfIdentifier(n.text);
        if (sym && PARSER_SYMBOLS.has(sym)) found = true;
      } else if (ts.isPropertyAccessExpression(n)) {
        const name = n.name.text;
        if (name === "syntaxTree" || name === "ensureSyntaxTree") found = true;
        else if (
          name === "parse" &&
          (isGfmParserExpr(n.expression) || isLezerParserExpr(n.expression))
        ) {
          found = true;
        } else if (name === "parser" && isLezerParserExpr(n)) found = true;
      }
      ts.forEachChild(n, scan);
    };
    scan(node);
    return found;
  };

  const checkExportDeclarationAlias = (node) => {
    if (node.moduleSpecifier && ts.isStringLiteralLike(node.moduleSpecifier)) {
      const spec = node.moduleSpecifier.text;
      const parserSource =
        spec.startsWith("@lezer/") ||
        spec === "@codemirror/language" ||
        /(^|\/)markdownParser(\.\w+)?$/.test(spec);
      if (!parserSource) return;
      if (!node.exportClause) {
        emit("X", abs, rel, lineOf(sourceFile, node), `export * from ${spec}`);
        return;
      }
      if (ts.isNamespaceExport(node.exportClause)) {
        emit(
          "X",
          abs,
          rel,
          lineOf(sourceFile, node),
          `export * as ${node.exportClause.name.text} from ${spec}`,
        );
        return;
      }
      if (ts.isNamedExports(node.exportClause)) {
        for (const el of node.exportClause.elements) {
          const original = el.propertyName ? el.propertyName.text : el.name.text;
          if (PARSER_EXPORT_NAMES.has(original)) {
            emit(
              "X",
              abs,
              rel,
              lineOf(sourceFile, el),
              `re-export ${original} as ${el.name.text} from ${spec}`,
            );
          }
        }
      }
      return;
    }
    if (node.exportClause && ts.isNamedExports(node.exportClause)) {
      for (const el of node.exportClause.elements) {
        const local = el.propertyName ? el.propertyName.text : el.name.text;
        const sym = symbolOfIdentifier(local);
        if (
          (sym && PARSER_SYMBOLS.has(sym)) ||
          local === "gfmParser" ||
          local === "syntaxTree" ||
          local === "ensureSyntaxTree" ||
          local === "parse"
        ) {
          emit(
            "X",
            abs,
            rel,
            lineOf(sourceFile, el),
            `alias export ${local} as ${el.name.text}`,
          );
        }
      }
    }
  };

  const checkExportedVariable = (stmt) => {
    for (const decl of stmt.declarationList.declarations) {
      const init = decl.initializer;
      if (!init) continue;
      const name = ts.isIdentifier(decl.name) ? decl.name.text : "";
      const sym = symbolOfExpression(init);
      let parserRelated = sym !== null && PARSER_SYMBOLS.has(sym);
      if (!parserRelated && (ts.isArrowFunction(init) || ts.isFunctionExpression(init))) {
        parserRelated = containsParserReference(init);
      }
      // markdownParser.ts 的 `export const gfmParser = baseParser.configure(...)` 是定义本身，不是别名。
      if (name === "gfmParser" && sym === "lezerParser") parserRelated = false;
      if (parserRelated) {
        emit(
          "X",
          abs,
          rel,
          lineOf(sourceFile, decl),
          `export alias ${name || "<destructure>"} (${sym ?? "parse wrapper"})`,
        );
      }
    }
  };

  const visit = (node) => {
    if (ts.isImportDeclaration(node)) {
      if (node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) {
        const spec = node.moduleSpecifier.text;
        emitImport(sourceFile, abs, rel, node, spec, importTypeOnly(node));
        if (spec.startsWith("@lezer/")) {
          const clause = node.importClause;
          if (
            clause &&
            !clause.isTypeOnly &&
            clause.namedBindings &&
            ts.isNamedImports(clause.namedBindings)
          ) {
            for (const el of clause.namedBindings.elements) {
              if (el.isTypeOnly) continue;
              const imported = el.propertyName ? el.propertyName.text : el.name.text;
              if (imported === "parser") {
                emit("L", abs, rel, lineOf(sourceFile, node), `import parser from ${spec}`);
              }
            }
          }
        }
      }
    } else if (ts.isImportEqualsDeclaration(node)) {
      const ref = node.moduleReference;
      if (ts.isExternalModuleReference(ref)) {
        if (ref.expression && ts.isStringLiteralLike(ref.expression)) {
          emitImport(
            sourceFile,
            abs,
            rel,
            node,
            ref.expression.text,
            Boolean(node.isTypeOnly),
          );
        } else {
          emit("U", abs, rel, lineOf(sourceFile, node), "import = require(<non-literal>)");
        }
      }
    } else if (ts.isExportDeclaration(node)) {
      if (node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) {
        emitImport(
          sourceFile,
          abs,
          rel,
          node,
          node.moduleSpecifier.text,
          exportTypeOnly(node),
        );
      }
      checkExportDeclarationAlias(node);
    } else if (ts.isExportAssignment(node)) {
      const sym = symbolOfExpression(node.expression);
      if (sym && PARSER_SYMBOLS.has(sym)) {
        emit("X", abs, rel, lineOf(sourceFile, node), `export alias of ${sym}`);
      } else if (
        ts.isPropertyAccessExpression(node.expression) &&
        (node.expression.name.text === "parse" ||
          node.expression.name.text === "syntaxTree" ||
          node.expression.name.text === "ensureSyntaxTree")
      ) {
        emit(
          "X",
          abs,
          rel,
          lineOf(sourceFile, node),
          `export alias of ${node.expression.name.text}`,
        );
      }
    } else if (ts.isVariableStatement(node) && hasExportModifier(node)) {
      checkExportedVariable(node);
    } else if (ts.isCallExpression(node)) {
      const expr = node.expression;
      const arg = node.arguments[0];
      if (expr.kind === ts.SyntaxKind.ImportKeyword) {
        if (arg && ts.isStringLiteralLike(arg)) {
          emitImport(sourceFile, abs, rel, node, arg.text, false);
        } else {
          const raw = arg ? arg.getText(sourceFile).slice(0, 80) : "";
          emit("U", abs, rel, lineOf(sourceFile, node), `dynamic import(${raw})`);
        }
      } else if (ts.isIdentifier(expr) && expr.text === "require") {
        if (arg && ts.isStringLiteralLike(arg)) {
          emitImport(sourceFile, abs, rel, node, arg.text, false);
        } else {
          const raw = arg ? arg.getText(sourceFile).slice(0, 80) : "";
          emit("U", abs, rel, lineOf(sourceFile, node), `require(${raw})`);
        }
      } else if (ts.isPropertyAccessExpression(expr)) {
        const name = expr.name.text;
        if (name === "parse" && isGfmParserExpr(expr.expression)) {
          emit("P", abs, rel, lineOf(sourceFile, node), "gfmParser.parse");
        } else if (name === "configure" && isLezerParserExpr(expr.expression)) {
          emit("L", abs, rel, lineOf(sourceFile, node), "parser.configure");
        } else if (name === "syntaxTree" || name === "ensureSyntaxTree") {
          emit("P", abs, rel, lineOf(sourceFile, node), name);
        }
      } else if (ts.isIdentifier(expr)) {
        const sym = symbols.get(expr.text);
        if (sym === "syntaxTree" || sym === "ensureSyntaxTree") {
          emit("P", abs, rel, lineOf(sourceFile, node), expr.text);
        } else if (sym === "parseFn") {
          emit("P", abs, rel, lineOf(sourceFile, node), expr.text);
        } else if (expr.text === "syntaxTree" || expr.text === "ensureSyntaxTree") {
          emit("P", abs, rel, lineOf(sourceFile, node), expr.text);
        }
      }
    }

    if (ts.isIdentifier(node) && node.text === "gfmParser") {
      emit("G", abs, rel, lineOf(sourceFile, node));
    }
    ts.forEachChild(node, visit);
  };
  visit(sourceFile);
}

process.stdout.write(out.length > 0 ? `${out.join("\n")}\n` : "");
