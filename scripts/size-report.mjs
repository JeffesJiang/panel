#!/usr/bin/env node
// 包体分项报告（需求文档 NFR-5b；技术验证 S1）。
//
// 用法：
//   node scripts/size-report.mjs                 # 读默认路径下的构建产物
//   node scripts/size-report.mjs --json out.json # 另存一份机器可读的结果（CI 用）
//
// 口径（都是十进制 MB，1 MB = 1,000,000 字节，比二进制换算更严）：
// - Rust 二进制：`specpanel.exe`。Tauri 把前端资源内嵌在二进制里，所以它已经包含前端，
//   对照的是「二进制 5 MB + 前端 1.5 MB」两项之和。
// - 前端 bundle：`dist/` 目录。同时给出原始大小和 gzip 大小，gzip 值对照 1.5 MB 基线
//   （内嵌进二进制时是压缩存放的）。
// - 数据资产：`src-tauri/resources/`。M1 还没有规格库，目前是 0。
// - 安装器 / 清单开销：安装包大小减去二进制，最小按 0 算。安装包是压缩过的，
//   所以这个数只会偏低，真实开销不会比它更大太多。
//
// 有组件超出基线，或者构建产物找不到时，退出码为 1（CI 会因此失败）。
// 只想看看现有产物、允许缺文件时加 `--allow-missing`。

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { parseArgs } from "node:util";

const MB = 1_000_000;

const { values } = parseArgs({
  options: {
    exe: { type: "string" },
    dist: { type: "string" },
    installer: { type: "string" },
    json: { type: "string" },
    "allow-missing": { type: "boolean", default: false },
  },
});

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

function firstExisting(candidates) {
  return candidates.map((path) => resolve(root, path)).find((path) => existsSync(path)) ?? null;
}

function findInstaller(directory) {
  const absolute = resolve(root, directory);
  if (!existsSync(absolute)) {
    return null;
  }
  const name = readdirSync(absolute).find((entry) => entry.endsWith("-setup.exe"));
  return name ? join(absolute, name) : null;
}

function walk(directory) {
  const entries = readdirSync(directory, { withFileTypes: true });
  return entries.flatMap((entry) => {
    const path = join(directory, entry.name);
    return entry.isDirectory() ? walk(path) : [path];
  });
}

function fileSize(path) {
  return statSync(path).size;
}

function directorySize(directory) {
  return walk(directory).reduce((sum, path) => sum + fileSize(path), 0);
}

function gzipSize(path) {
  return gzipSync(readFileSync(path), { level: 9 }).length;
}

const exe = values.exe ? resolve(values.exe) : firstExisting([
  "target/release/specpanel.exe",
  "src-tauri/target/release/specpanel.exe",
]);
const dist = values.dist ? resolve(values.dist) : firstExisting(["dist"]);
const installer = values.installer
  ? resolve(values.installer)
  : findInstaller("target/release/bundle/nsis") ?? findInstaller("src-tauri/target/release/bundle/nsis");
const resources = firstExisting(["src-tauri/resources"]);

function formatMb(bytes) {
  return `${(bytes / MB).toFixed(2)} MB`;
}

const rows = [];
let failed = false;

function addRow({ label, bytes, budgetBytes, note = "", path }) {
  if (bytes === null) {
    rows.push({ label, status: "未找到", detail: "—", budget: budgetBytes === null ? "—" : formatMb(budgetBytes), note, path });
    if (!values["allow-missing"]) {
      failed = true;
    }
    return 0;
  }
  let status = "OK";
  if (budgetBytes !== null && bytes > budgetBytes) {
    status = "超出";
    failed = true;
  }
  rows.push({
    label,
    status,
    detail: formatMb(bytes),
    budget: budgetBytes === null ? "—" : `≤ ${formatMb(budgetBytes)}`,
    note,
    bytes,
    path,
  });
  return bytes;
}

const exeBytes = addRow({
  label: "Rust 二进制（含内嵌前端）",
  bytes: exe ? fileSize(exe) : null,
  budgetBytes: 5 * MB + 1.5 * MB,
  note: exe ? "" : "先运行 npm run tauri build",
  path: exe,
});

let frontendBytes = 0;
let frontendGzip = 0;
if (dist) {
  const files = walk(dist);
  frontendBytes = files.reduce((sum, path) => sum + fileSize(path), 0);
  frontendGzip = files.reduce((sum, path) => sum + gzipSize(path), 0);
}
addRow({
  label: "  其中：前端 bundle（gzip）",
  bytes: dist ? frontendGzip : null,
  budgetBytes: 1.5 * MB,
  note: dist ? `原始 ${formatMb(frontendBytes)}` : "",
  path: dist,
});

const resourcesBytes = addRow({
  label: "数据资产",
  bytes: resources ? directorySize(resources) : 0,
  budgetBytes: 7 * MB,
  note: resources ? "" : "还没有规格库，记 0",
  path: resources,
});

const installerBytes = installer ? fileSize(installer) : null;
addRow({
  label: "NSIS 安装包",
  bytes: installerBytes,
  budgetBytes: null,
  path: installer,
});

const overheadBytes = installerBytes === null ? null : Math.max(0, installerBytes - exeBytes - resourcesBytes);
const overhead = addRow({
  label: "安装器 / 清单开销",
  bytes: overheadBytes,
  budgetBytes: 1 * MB,
  note: installerBytes !== null && installerBytes < exeBytes + resourcesBytes ? "安装包经过压缩，开销按 0 计" : "",
});

const widestLabel = Math.max(...rows.map((row) => row.label.length));
const widestDetail = Math.max(...rows.map((row) => row.detail.length));
const widestBudget = Math.max(...rows.map((row) => row.budget.length));

console.log("包体分项（需求文档 NFR-5b）\n");
for (const row of rows) {
  const padding = " ".repeat(Math.max(0, widestLabel - row.label.length));
  console.log(
    `${row.label}${padding}  ${row.detail.padEnd(widestDetail)}  ${row.budget.padEnd(widestBudget)}  ${row.status}${row.note ? `   ${row.note}` : ""}`,
  );
}

const totalBytes = exeBytes + resourcesBytes + overhead;
console.log(`\n合计（二进制 + 数据资产 + 开销）：${formatMb(totalBytes)}，上限 < 15.00 MB`);
if (totalBytes >= 15 * MB) {
  failed = true;
}

if (values.json) {
  const report = {
    unit: "byte",
    measuredAt: new Date().toISOString(),
    components: Object.fromEntries(
      rows.map((row, index) => [`row${index}`, {
        label: row.label.trim(),
        bytes: row.bytes ?? null,
        budgetBytes: row.budget === "—" ? null : Number(row.budget.replace(/[^\d.]/g, "")) * MB,
        status: row.status,
      }]),
    ),
    totalBytes,
    withinLimit: totalBytes < 15 * MB,
  };
  const { writeFileSync } = await import("node:fs");
  writeFileSync(resolve(values.json), `${JSON.stringify(report, null, 2)}\n`);
}

if (failed) {
  console.error("\n有组件超出基线或构建产物缺失。");
  process.exitCode = 1;
}
