// @ts-check
/**
 * 生成应用图标。
 *
 * 图形取自开源图标库 Lucide 的 `badge-japanese-yen`（ISC License，
 * https://lucide.dev/icons/badge-japanese-yen），叠在深色圆角底上，
 * 再交给 `tauri icon` 输出各平台需要的尺寸。
 *
 * 本脚本只产出 PNG / ICO，仓库里不存放 SVG 源文件。
 *
 * 用法：pnpm icon
 */
import { execFileSync } from "node:child_process";
import { mkdtempSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { BadgeJapaneseYen } from "lucide";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tauriCli = join(root, "node_modules", "@tauri-apps", "cli", "tauri.js");

const SIZE = 1024;
/** 图形占画布的比例 */
const SCALE = 0.76;
/** Lucide 图标画在 24×24 栅格上 */
const unit = (SIZE * SCALE) / 24;
const offset = (SIZE - SIZE * SCALE) / 2;

const attrs = (/** @type {Record<string, unknown>} */ obj) =>
  Object.entries(obj)
    .map(([k, v]) => `${k}="${v}"`)
    .join(" ");

// 第一个节点是徽章轮廓，其余是 ¥ 字形
const [badge, ...glyph] = BadgeJapaneseYen;
if (badge[0] !== "path") {
  throw new Error("Lucide 图标结构与预期不符，请检查本脚本");
}

const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#2B2730"/>
      <stop offset="1" stop-color="#141216"/>
    </linearGradient>
    <linearGradient id="coin" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#FFE08A"/>
      <stop offset="0.55" stop-color="#F5B942"/>
      <stop offset="1" stop-color="#D9891C"/>
    </linearGradient>
  </defs>
  <rect width="${SIZE}" height="${SIZE}" rx="${Math.round(SIZE * 0.22)}" fill="url(#bg)"/>
  <g transform="translate(${offset} ${offset}) scale(${unit})" stroke-linecap="round" stroke-linejoin="round">
    <path ${attrs(badge[1])} fill="url(#coin)" stroke="url(#coin)" stroke-width="1.2"/>
    ${glyph
      .map(
        ([tag, a]) =>
          `<${tag} ${attrs(a)} fill="none" stroke="#1B1610" stroke-width="2.2"/>`,
      )
      .join("\n    ")}
  </g>
</svg>
`;

const work = mkdtempSync(join(tmpdir(), "oxhorse-icon-"));
try {
  const source = join(work, "app-icon.svg");
  writeFileSync(source, svg);
  const run = (/** @type {string[]} */ args) =>
    execFileSync(process.execPath, [tauriCli, "icon", source, ...args], {
      stdio: "inherit",
      cwd: root,
    });
  run(["-o", join(root, "src-tauri", "icons")]);
  run(["-o", join(root, "assets"), "-p", "1024"]);
  // 1024 母版：README、商店截图等处使用
  renameSync(join(root, "assets", "1024x1024.png"), join(root, "assets", "app-icon.png"));
} finally {
  rmSync(work, { recursive: true, force: true });
}

// 应用只发桌面端，用不到移动端图标
for (const dir of ["android", "ios"]) {
  rmSync(join(root, "src-tauri", "icons", dir), { recursive: true, force: true });
}
console.log("应用图标已生成：src-tauri/icons/* 与 assets/app-icon.png");
