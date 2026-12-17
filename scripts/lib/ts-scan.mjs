#!/usr/bin/env node
// 边界检查用轻量 TS 扫描器（v0.12.18 B7a 复核修复）。
//
// R4/R6/R7 的判据此前靠逐行 grep：注释/字符串里的 `from`/`gfmParser` 会误报，
// 多行 `import type { … } from` 与 `import { type X }` 又会被当成值依赖漏判，
// 正则字面量/JSX 文本里的文本也会混进扫描结果。这里用 TypeScript 的语法树
// 做一次只读扫描，输出制表符分隔的记录，策略（白名单/层级）仍留在 shell 里：
//
//   I  abs  rel  line  specifier  resolvedRel  typeOnly
//   G  abs  rel  line
//   P  abs  rel  line  call
//
// 只输出 .ts/.tsx/.js/.jsx；跳过 __tests__（测试不是随包运行时）。
// 这不是业务代码，不参与构建；依赖仓库已钉住的 typescript devDependency。
import { readdirSync, readFileSync } from "node:fs";
import { join, posix, relative, resolve } from "node:path";
import ts from "typescript";

const root = resolve(process.argv[2] ?? ".");
const files = [];
const SKIP_DIRS = new Set(["__tests__", "node_modules", ".git", "dist", "target"]);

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
    } else if (/\.(ts|tsx|js|jsx)$/.test(entry.name)) {
      files.push(full);
    }
  }
}

walk(root);

const out = [];
const posixAbs = (p) => p.replace(/\\/g, "/");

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
  out.push(
    ["I", abs, rel, lineOf(sourceFile, node), specifier, resolved, typeOnly ? "1" : "0"].join("\t"),
  );
}

for (const file of files) {
  const text = readFileSync(file, "utf8");
  const abs = posixAbs(file);
  const rel = relative(root, file).replace(/\\/g, "/");
  const scriptKind = file.endsWith(".tsx")
    ? ts.ScriptKind.TSX
    : file.endsWith(".jsx")
      ? ts.ScriptKind.JSX
      : file.endsWith(".js")
        ? ts.ScriptKind.JS
        : ts.ScriptKind.TS;
  const sourceFile = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, scriptKind);

  const visit = (node) => {
    if (ts.isImportDeclaration(node)) {
      if (node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) {
        emitImport(sourceFile, abs, rel, node, node.moduleSpecifier.text, importTypeOnly(node));
      }
    } else if (ts.isExportDeclaration(node)) {
      if (node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) {
        emitImport(sourceFile, abs, rel, node, node.moduleSpecifier.text, exportTypeOnly(node));
      }
    } else if (ts.isCallExpression(node)) {
      const expr = node.expression;
      if (expr.kind === ts.SyntaxKind.ImportKeyword) {
        const arg = node.arguments[0];
        if (arg && ts.isStringLiteralLike(arg)) {
          emitImport(sourceFile, abs, rel, node, arg.text, false);
        }
      } else if (
        ts.isPropertyAccessExpression(expr) &&
        ts.isIdentifier(expr.expression) &&
        expr.expression.text === "gfmParser" &&
        expr.name.text === "parse"
      ) {
        out.push(["P", abs, rel, lineOf(sourceFile, node), "gfmParser.parse"].join("\t"));
      } else if (
        ts.isIdentifier(expr) &&
        (expr.text === "syntaxTree" || expr.text === "ensureSyntaxTree")
      ) {
        out.push(["P", abs, rel, lineOf(sourceFile, node), expr.text].join("\t"));
      } else if (
        ts.isPropertyAccessExpression(expr) &&
        (expr.name.text === "syntaxTree" || expr.name.text === "ensureSyntaxTree")
      ) {
        out.push(["P", abs, rel, lineOf(sourceFile, node), expr.name.text].join("\t"));
      }
    }

    if (ts.isIdentifier(node) && node.text === "gfmParser") {
      out.push(["G", abs, rel, lineOf(sourceFile, node)].join("\t"));
    }
    ts.forEachChild(node, visit);
  };
  visit(sourceFile);
}

process.stdout.write(out.length > 0 ? `${out.join("\n")}\n` : "");
