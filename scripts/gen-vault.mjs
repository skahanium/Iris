#!/usr/bin/env node
// 生成性能基线 vault（S5 §4.4）：2,000 篇笔记（中英混合、嵌套目录、10 篇 3 万字长文）。
// 用法：node scripts/gen-vault.mjs [输出目录]

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const out = process.argv[2] ?? "/tmp/iris-perf-vault";
const NOTES = 2000;
const LONG_DOCS = 10;
const LONG_CHARS = 30000;

mkdirSync(out, { recursive: true });

const topics = ["文献", "实验", "会议", "review", "draft", "notes", "读书", "idea"];
const body = (i, long = false) => {
  const head = `# ${topics[i % topics.length]}-${i}\n\n`;
  const para = `这是第 ${i} 篇笔记的正文，中英混合 mixed content with emoji \u{1f600}。` +
    `关键句：把文件夹当数据库使用。Keyword: local-first, plain-text.\n\n`;
  if (long) {
    return head + para.repeat(Math.ceil(LONG_CHARS / para.length)).slice(0, LONG_CHARS);
  }
  return head + para.repeat(3);
};

let made = 0;
for (let i = 0; i < NOTES; i += 1) {
  const dir = i < LONG_DOCS ? "长文" : `分类${String(i % 20).padStart(2, "0")}/${i % 3}`;
  const path = join(out, dir, `note-${String(i).padStart(4, "0")}.md`);
  mkdirSync(join(out, dir), { recursive: true });
  writeFileSync(path, body(i, i < LONG_DOCS), "utf-8");
  made += 1;
}
console.log(`已生成 ${made} 篇到 ${out}（含 ${LONG_DOCS} 篇约 ${LONG_CHARS} 字长文）`);
