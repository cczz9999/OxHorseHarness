// @ts-check
/**
 * 重新生成 README 里的截图（docs/screenshots/）。
 *
 * 自己起一个开发服务器，再用无头 Edge 按 2 倍像素给各个窗口截图：
 * - 主面板的各个页面：高度取到内容为止（最多到某一张完整的卡片），不留大片空白，也不把卡片切一半
 * - 悬浮窗：透明页面直接截图是黑的，所以垫一张深色渐变背景，卡片在画幅里居中
 * - 动画全部关掉：滚动到一半的数字拍出来是重影
 *
 * 用法：pnpm shots（需要本机装有 Microsoft Edge；路径不对时用环境变量 EDGE_PATH 指定）
 */
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { createServer } from "vite";

import { createCdp, sleep } from "./lib/cdp.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const OUT = join(ROOT, "docs", "screenshots");
const EDGE =
  process.env.EDGE_PATH ?? "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
/** 调试端口：和调试正在运行的应用用的 9222 错开 */
const DEBUG_PORT = 9333;
/** 像素倍率：README 里在高分屏上是清晰的 */
const SCALE = 2;
/** 悬浮窗截图的画幅（逻辑像素）：四张一样大，在 README 里排成整齐的 2×2 */
const FRAME = { width: 440, height: 560 };
const PANEL_WIDTH = 1000;
/** 主面板截图的最大高度：再长就把后面的卡片留给读者自己去看 */
const PANEL_MAX_HEIGHT = 1000;
/** 截到某一张卡片为止时，卡片下面留的边 */
const CUT_MARGIN = 12;
/** 内容下面的留白：各页面自己的 padding-bottom，设置页没有这一段，就按这个数补上 */
const PAGE_BOTTOM = 32;
const JPEG_QUALITY = 86;

/** 悬浮窗背后的"壁纸" */
const BACKDROP = [
  "radial-gradient(58% 44% at 20% 16%, rgba(56, 189, 248, 0.26), transparent 100%)",
  "radial-gradient(62% 48% at 86% 30%, rgba(167, 139, 250, 0.30), transparent 100%)",
  "radial-gradient(60% 46% at 26% 94%, rgba(251, 113, 133, 0.20), transparent 100%)",
  "radial-gradient(52% 40% at 90% 98%, rgba(52, 211, 153, 0.18), transparent 100%)",
  "linear-gradient(160deg, #2b3042 0%, #191c26 100%)",
].join(",\n       ");

/** 截图里用的示例心愿（只存在于预览的假数据里） */
const WISHES = [
  { id: "shot-1", name: "Switch 2", price: 3699, basis: "month" },
  { id: "shot-2", name: "一把好键盘", price: 899, basis: "today" },
  { id: "shot-3", name: "周末去泡温泉", price: 680, basis: "month" },
];
/** 英文界面的截图用的心愿：界面的其余文字是英文的，心愿名也换成英文 */
const WISHES_EN = [
  { id: "shot-1", name: "Switch 2", price: 3699, basis: "month" },
  { id: "shot-2", name: "A really good keyboard", price: 899, basis: "today" },
  { id: "shot-3", name: "A hot-spring weekend", price: 680, basis: "month" },
];

const cdp = createCdp(DEBUG_PORT, 30_000);
let session = null;

async function until(probe, label, timeoutMs = 30_000) {
  const deadline = Date.now() + timeoutMs;
  let last = "";
  while (Date.now() < deadline) {
    try {
      const value = await probe();
      if (value) return value;
    } catch (error) {
      last = error instanceof Error ? error.message : String(error);
    }
    await sleep(300);
  }
  throw new Error(`等待超时：${label}${last ? `（最后一次错误：${last}）` : ""}`);
}

const evaluate = (expression) => cdp.evaluate(session, expression);

async function setViewport(width, height) {
  await session.send("Emulation.setDeviceMetricsOverride", {
    width: Math.round(width),
    height: Math.round(height),
    deviceScaleFactor: SCALE,
    mobile: false,
  });
  await sleep(400);
}

/** 打开一个预览地址，等它渲染出 `ready` 选中的元素 */
async function goto(url, ready) {
  await session.send("Page.navigate", { url });
  await until(
    () =>
      evaluate(`(async () => {
        if (location.href !== ${JSON.stringify(url)} || document.readyState !== "complete") return false
        if (!document.querySelector(${JSON.stringify(ready)})) return false
        await document.fonts.ready
        return true
      })()`),
    `打开 ${url}`,
  );
  // 等第一轮数据和数字稳定
  await sleep(1500);
}

/** 改预览用的假配置。`mutate` 是一段函数源码，收到配置对象直接改 */
async function patchSettings(mutate) {
  await evaluate(`(async () => {
    const url = performance.getEntriesByType("resource").map((entry) => entry.name)
      .find((name) => /\\/src\\/api\\/mock\\.ts/.test(name))
    const mock = await import(url)
    const settings = await mock.mockInvoke("get_settings")
    ;(${mutate})(settings)
    await mock.mockInvoke("save_settings", { settings })
    return true
  })()`);
  await sleep(800);
}

/** 关掉所有动画和过渡 */
async function freeze() {
  await evaluate(`(() => {
    if (!document.getElementById("shot-freeze")) {
      const style = document.createElement("style")
      style.id = "shot-freeze"
      style.textContent = "*,*::before,*::after{animation:none!important;transition:none!important}"
      document.head.append(style)
    }
    return true
  })()`);
}

async function save(file, clip) {
  const { data } = await session.send("Page.captureScreenshot", {
    format: "jpeg",
    quality: JPEG_QUALITY,
    ...(clip ? { clip: { ...clip, scale: 1 } } : {}),
  });
  const path = join(OUT, file);
  writeFileSync(path, Buffer.from(data, "base64"));
  const kb = Math.round(statSync(path).size / 1024);
  const size = clip ? `${clip.width}×${clip.height}` : "整个视口";
  console.log(`  ${file.padEnd(28)} 逻辑 ${size}，${kb} KB`);
}

// ─────────────── 悬浮窗 ───────────────

async function floatShot(
  base,
  file,
  { state = "working", cat = false, menu = false, lang = "zh-CN" } = {},
) {
  await goto(`${base}/?win=float&state=${state}&lang=${lang}`, ".fcard");
  await setViewport(FRAME.width, FRAME.height);
  await freeze();
  // 农历只在中文界面里有
  const items = { time: true, lunar: lang === "zh-CN", character: cat };
  await patchSettings(`(settings) => {
    Object.assign(settings.display.showItems, ${JSON.stringify(items)})
    settings.wish.items = ${JSON.stringify(lang === "en-US" ? WISHES_EN : WISHES)}
  }`);
  await evaluate(`(() => {
    document.body.style.background = ${JSON.stringify(BACKDROP)}
    const root = document.querySelector(".float")
    const { width, height } = document.querySelector(".fcard").getBoundingClientRect()
    root.style.left = Math.round((${FRAME.width} - width) / 2) + "px"
    // 带菜单的那张：卡片往上挪，给下面的菜单腾地方；其余几张上下居中
    root.style.top = ${menu ? "30" : `Math.round((${FRAME.height} - height) / 2)`} + "px"
    return true
  })()`);
  if (menu) {
    // 预览里菜单画在右键的位置：先弹出来量一下大小，再挪到卡片上——
    // 顶在标题行下面，卡片的状态和日期还露在上面，看得出菜单是属于它的
    await evaluate(`(async () => {
      const card = document.querySelector(".fcard")
      const fire = (x, y) => card.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: x, clientY: y }))
      fire(0, 0)
      await new Promise((resolve) => setTimeout(resolve, 500))
      const box = document.querySelector(".fmenu").getBoundingClientRect()
      fire(${FRAME.width} - 26 - box.width, card.getBoundingClientRect().top + 56)
      return true
    })()`);
    await sleep(700);
  }
  await sleep(1300);
  await save(file);
}

// ─────────────── 主面板 ───────────────

/** `max`：这一页最多截多高，不写就用 PANEL_MAX_HEIGHT */
const PAGES = [
  { nav: "统计", file: "panel-stats.jpg" },
  { nav: "摸鱼统计", file: "panel-monitor.jpg" },
  { nav: "日历", file: "panel-calendar.jpg" },
  // 心愿单在 README 里和日历并排，截到第一张卡片为止，两张图的高度差不多
  { nav: "心愿单", file: "panel-wishes.jpg", max: 700 },
  { nav: "设置", file: "panel-settings.jpg" },
];

async function panelShots(base) {
  await goto(`${base}/?win=panel`, ".nav");
  await setViewport(PANEL_WIDTH, 700);
  await freeze();
  await patchSettings(`(settings) => {
    settings.monitor.enabled = true
    settings.wish.items = ${JSON.stringify(WISHES)}
    settings.wish.equivalents = settings.wish.equivalents.slice(0, 5)
  }`);
  for (const { nav, file, max = PANEL_MAX_HEIGHT } of PAGES) {
    await evaluate(`(() => {
      [...document.querySelectorAll(".nav")].find((button) => button.textContent.includes(${JSON.stringify(nav)})).click()
      return true
    })()`);
    await sleep(1500);
    const height = await evaluate(`(() => {
      const main = document.querySelector(".panel__main")
      const page = [...main.children].find((element) => element.getBoundingClientRect().width > 0)
      const top = page.getBoundingClientRect().top + main.scrollTop
      const bottomOf = (element) => element.getBoundingClientRect().bottom + main.scrollTop - top
      const visible = (element) => element.getBoundingClientRect().width > 0
      const blocks = [...page.querySelectorAll(".card, .today, .ranges")]
        .filter((element) => visible(element) && !element.parentElement.closest(".card, .ranges"))
      // 内容有多长按最后一块内容的下沿算，不能量页面自己：它至少和窗口一样高，短页面会被当成已经填满
      const desc = page.querySelector(".section-desc")
      const content = Math.max(...blocks.map(bottomOf), bottomOf(desc ?? page))
      const rest = Math.max(Number.parseFloat(getComputedStyle(page).paddingBottom), ${PAGE_BOTTOM})
      const max = ${max}
      if (content + rest <= max) return content + rest
      // 太长了：截到放得下的最后一张完整卡片为止，下面只留一条比卡片间距窄的边，免得露出下一张卡片
      const fitting = blocks.map(bottomOf).filter((bottom) => bottom + ${CUT_MARGIN} <= max)
      return fitting.length ? Math.max(...fitting) + ${CUT_MARGIN} : content + rest
    })()`);
    await setViewport(PANEL_WIDTH, height);
    await sleep(600);
    await save(file);
  }
}

// ─────────────── Flex 全屏看板 ───────────────

async function flexShot(base) {
  await goto(`${base}/?win=flex`, ".flex");
  await setViewport(1280, 720);
  await freeze();
  await sleep(1000);
  // 看板的内容居中、四周很空：按内容的范围裁出来，只留一圈边
  const clip = await evaluate(`(() => {
    const parts = [...document.querySelectorAll(".flex__body > *")]
    const rects = parts.map((element) => element.getBoundingClientRect())
    const left = Math.min(...rects.map((rect) => rect.left))
    const right = Math.max(...rects.map((rect) => rect.right))
    const top = Math.min(...rects.map((rect) => rect.top))
    const bottom = Math.max(...rects.map((rect) => rect.bottom))
    const pad = 48
    return {
      x: Math.floor(left - pad),
      y: Math.floor(top - pad),
      width: Math.ceil(right - left + pad * 2),
      height: Math.ceil(bottom - top + pad * 2),
    }
  })()`);
  await save("flex.jpg", clip);
}

// ─────────────── 主流程 ───────────────

const profile = mkdtempSync(join(tmpdir(), "oxhorse-shots-"));
const edge = spawn(
  EDGE,
  [
    "--headless=new",
    `--remote-debugging-port=${DEBUG_PORT}`,
    `--user-data-dir=${profile}`,
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-extensions",
    "--hide-scrollbars",
    "--force-color-profile=srgb",
    "--window-size=1000,700",
    "about:blank",
  ],
  { stdio: "ignore" },
);
let server = null;

try {
  await until(async () => (await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/version`)).ok, "Edge 的调试端口");
  const [page] = (await cdp.targets()).filter((target) => target.type === "page");
  session = await cdp.connect(page.webSocketDebuggerUrl);
  await session.send("Page.enable");

  server = await createServer({ root: ROOT, logLevel: "error", server: { port: 1420, strictPort: false } });
  await server.listen();
  const base = server.resolvedUrls.local[0].replace(/\/$/, "");

  console.log("悬浮窗");
  await floatShot(base, "float-card.jpg");
  await floatShot(base, "float-card-overtime.jpg", { state: "overtime" });
  await floatShot(base, "float-card-cat.jpg", { cat: true });
  await floatShot(base, "float-menu.jpg", { menu: true });
  await floatShot(base, "float-en.jpg", { lang: "en-US" });
  await floatShot(base, "float-menu-en.jpg", { menu: true, lang: "en-US" });

  console.log("主面板");
  await panelShots(base);

  console.log("Flex 全屏看板");
  await flexShot(base);
  console.log(`\n已写入 ${OUT}`);
} finally {
  try {
    await session?.send("Browser.close");
  } catch {
    // 浏览器已经不在了
  }
  session?.close();
  await server?.close();
  // 等 Edge 把配置目录里的文件放开，再删
  for (let attempt = 0; attempt < 20; attempt++) {
    try {
      rmSync(profile, { recursive: true, force: true });
      break;
    } catch {
      if (attempt === 0) edge.kill();
      await sleep(500);
    }
  }
}
