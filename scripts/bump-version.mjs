// @ts-check
/**
 * 统一修改版本号。
 *
 * 版本号写在三个地方，必须保持一致（CI 会检查）：
 *   package.json / src-tauri/Cargo.toml / src-tauri/tauri.conf.json
 *
 * 用法：node scripts/bump-version.mjs 0.2.0
 */
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const next = process.argv[2];

if (!next || !/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(next)) {
  console.error("用法：node scripts/bump-version.mjs <版本号>，例如 node scripts/bump-version.mjs 0.2.0");
  process.exit(1);
}

/** 只替换文件里第一处匹配的内容，并确认替换前确实存在 */
function replaceOnce(file, pattern, replacement, label) {
  const text = readFileSync(file, "utf8");
  if (!pattern.test(text)) {
    console.error(`在 ${label} 里没找到版本号`);
    process.exit(1);
  }
  writeFileSync(file, text.replace(pattern, replacement));
  console.log(`${label} → ${next}`);
}

replaceOnce(
  join(root, "package.json"),
  /"version": "[^"]+"/,
  `"version": "${next}"`,
  "package.json",
);
replaceOnce(
  join(root, "src-tauri", "Cargo.toml"),
  /^version = "[^"]+"/m,
  `version = "${next}"`,
  "src-tauri/Cargo.toml",
);
replaceOnce(
  join(root, "src-tauri", "tauri.conf.json"),
  /"version": "[^"]+"/,
  `"version": "${next}"`,
  "src-tauri/tauri.conf.json",
);

console.log("完成。记得同步提交 Cargo.lock（下次构建会自动更新）。");
