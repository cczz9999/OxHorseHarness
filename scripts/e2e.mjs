// @ts-check
/**
 * 端到端回归。
 *
 * 把构建好的程序复制到一个临时的便携目录里启动（数据与日常使用的完全隔离），
 * 再通过调试协议操作真实的窗口和后端命令，逐项检查主要功能。
 *
 * 用法：
 *   node scripts/e2e.mjs [程序路径]
 *
 * 默认测试 src-tauri/target/release/OxHorseHarness.exe。
 * 同一时间只能运行一个牛马搭子实例：运行前请先退出已经在跑的那个。
 * 测试过程中屏幕上会出现悬浮窗和主面板，大约持续半分钟。
 */
import { execFileSync, spawn } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { createCdp, sleep } from "./lib/cdp.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const DEFAULT_EXE = join(root, "src-tauri", "target", "release", "OxHorseHarness.exe");
const exe = resolve(process.argv[2] ?? DEFAULT_EXE);
const PORT = 9333;
const cdp = createCdp(PORT, 12000);
const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));

const STATE_LABELS = {
  rest: "休息中",
  leave: "请假中",
  before: "未上班",
  working: "上班中",
  lunch: "午休回血",
  overtime: "加班中",
  off: "已下班",
};

// ─────────────── 小工具 ───────────────

const results = [];

function pass(name, note = "") {
  results.push({ name, ok: true });
  console.log(`  通过  ${name}${note ? ` —— ${note}` : ""}`);
}

function fail(name, why) {
  results.push({ name, ok: false, why });
  console.log(`  失败  ${name} —— ${why}`);
}

function skip(name, why) {
  results.push({ name, ok: true, skipped: true });
  console.log(`  跳过  ${name} —— ${why}`);
}

/** 跑一项检查：正常结束（无论有没有调用 done）算通过，抛错算失败 */
async function check(name, fn) {
  let recorded = false;
  try {
    await fn(
      (note) => {
        recorded = true;
        pass(name, note);
      },
      (why) => {
        recorded = true;
        skip(name, why);
      },
    );
    if (!recorded) pass(name);
  } catch (error) {
    if (!recorded) fail(name, error instanceof Error ? error.message : String(error));
  }
}

/** 读注册表；键不存在时返回空字符串 */
function readReg(...args) {
  try {
    return execFileSync("reg", args, {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      maxBuffer: 32 * 1024 * 1024,
    });
  } catch {
    return "";
  }
}

/**
 * 用 PowerShell 读悬浮窗（标题是"牛马搭子"）的状态。
 * 脚本从标准输入传入、只用 ASCII：不需要临时文件，不涉及执行策略和文件编码。
 */
function windowProbe(scriptBody) {
  // 一行 C#：声明几个 Win32 接口
  const source =
    'using System; using System.Runtime.InteropServices; public class Win {' +
    ' [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);' +
    ' [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);' +
    ' [DllImport("user32.dll")] public static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a);' +
    ' }';
  const script = [
    `Add-Type '${source}'`,
    // 标题用码点拼出来：725B 9A6C 642D 5B50 = 牛马搭子
    '$t = -join [char[]](0x725B, 0x9A6C, 0x642D, 0x5B50)',
    // 类名传真正的 null：PowerShell 会把 $null 传成空字符串，那样就找不到窗口
    '$h = [Win]::FindWindow([NullString]::Value, $t)',
    scriptBody,
  ].join('\n');
  return execFileSync(
    'powershell',
    ['-NoProfile', '-Command', '-'],
    { input: script, encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] },
  ).trim();
}

/**
 * 悬浮窗此刻在屏幕上是否可见。
 * 应用里悬浮窗、右键菜单、气泡、庆祝动画的标题相同，所以按进程枚举窗口，
 * 再用"标题 + 尺寸"认出悬浮窗（尺寸 = 页面视口 × 缩放比）。
 */
async function floatVisibleOnScreen() {
  const [width, height, ratio] = await cdp.evaluate(float, "[innerWidth, innerHeight, devicePixelRatio]");
  const [wantW, wantH] = [Math.round(width * ratio), Math.round(height * ratio)];
  return appWindows().some(
    (w) =>
      w.visible &&
      w.title === "牛马搭子" &&
      Math.abs(w.width - wantW) <= 6 &&
      Math.abs(w.height - wantH) <= 6,
  );
}

/** 悬浮窗的截图可见性标记：0 = 会出现在截图里，17 = 被系统排除在截图之外 */
function floatScreenshotAffinity() {
  return Number(windowProbe("$a = 0; [void][Win]::GetWindowDisplayAffinity($h, [ref]$a); $a"));
}

/** 跑一段 PowerShell：脚本从标准输入传入（只用 ASCII），返回输出 */
function runPowerShell(lines) {
  // 标准输入必须是 pipe：设成 ignore 的话脚本根本送不进去，PowerShell 什么都不做就退出
  return execFileSync(
    "powershell",
    ["-NoProfile", "-Command", "-"],
    { input: lines.join("\n"), encoding: "utf8", stdio: ["pipe", "pipe", "pipe"] },
  );
}

/**
 * 这个进程此刻的所有顶层窗口：[{ title, visible, width, height }]。
 * 应用里悬浮窗、右键菜单、气泡、庆祝动画的标题相同，光按标题分不清，所以按进程枚举并带上尺寸。
 */
function appWindows() {
  // 一行 C#：枚举窗口。标题以码点输出，避开控制台编码问题
  const source =
    "using System; using System.Text; using System.Runtime.InteropServices; public class WinEnum {" +
    " public delegate bool EnumProc(IntPtr h, IntPtr l);" +
    ' [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);' +
    ' [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);' +
    ' [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);' +
    ' [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);' +
    ' [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);' +
    ' [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);' +
    " [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L; public int T; public int R; public int B; }" +
    " public static string List(uint pid) {" +
    // PowerShell 不感知 DPI：不先声明的话，150% 缩放下量到的是被系统换算过的逻辑像素，和页面视口 × 缩放比对不上
    " SetThreadDpiAwarenessContext(new IntPtr(-4));" +
    " StringBuilder sb = new StringBuilder();" +
    " EnumWindows(delegate(IntPtr h, IntPtr l) {" +
    " uint p; GetWindowThreadProcessId(h, out p);" +
    " if (p == pid) {" +
    " StringBuilder t = new StringBuilder(256); GetWindowText(h, t, 256);" +
    " RECT r; GetWindowRect(h, out r);" +
    " StringBuilder c = new StringBuilder();" +
    ' foreach (char ch in t.ToString()) { c.Append(((int)ch).ToString("X4")); c.Append(","); }' +
    ' sb.Append(c); sb.Append("|"); sb.Append(IsWindowVisible(h)); sb.Append("|");' +
    ' sb.Append(r.R - r.L); sb.Append("x"); sb.Append(r.B - r.T); sb.Append("\\n");' +
    " }" +
    " return true;" +
    " }, IntPtr.Zero);" +
    " return sb.ToString();" +
    " } }";
  const output = runPowerShell([`Add-Type '${source}'`, `[WinEnum]::List(${child.pid})`]);
  return output
    .split(/\r?\n/)
    .filter(Boolean)
    .map((line) => {
      const [codes, visible, size] = line.trim().split("|");
      const title = codes
        .split(",")
        .filter(Boolean)
        .map((code) => String.fromCharCode(parseInt(code, 16)))
        .join("");
      const [width, height] = size.split("x").map(Number);
      return { title, visible: visible === "True", width, height };
    });
}

/** 此刻的前台窗口属于哪个进程（"pid=…;visible=…;name=…"） */
function foregroundInfo() {
  const source =
    "using System; using System.Runtime.InteropServices; public class Fg {" +
    ' [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();' +
    ' [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);' +
    ' [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h); }';
  return runPowerShell([
    `Add-Type '${source}'`,
    "$h = [Fg]::GetForegroundWindow()",
    "$p = 0",
    "[void][Fg]::GetWindowThreadProcessId($h, [ref]$p)",
    "'pid=' + $p + ';visible=' + [Fg]::IsWindowVisible($h) + ';name=' + (Get-Process -Id $p -ErrorAction SilentlyContinue).ProcessName",
  ]).trim();
}

/** 这台电脑已经多少秒没有键鼠输入了 */
function systemIdleSeconds() {
  const output = execFileSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      "Add-Type -AssemblyName System.Windows.Forms; [int][System.Windows.Forms.SystemInformation]::IdleInterval.TotalSeconds",
    ],
    { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] },
  );
  return Number(output.trim());
}

/** 等某个窗口的页面就绪（readyExpression 为真）并返回它的会话；还没就绪的连接随手关掉 */
async function openWhenReady(kind, readyExpression, timeoutMs, label) {
  return waitFor(async () => {
    const session = await cdp.tryOpen(kind);
    if (!session) return null;
    if (!(await cdp.evaluate(session, readyExpression))) {
      session.close();
      return null;
    }
    return session;
  }, timeoutMs, label);
}

/** 失败时帮助定位的现场：这个进程有哪些窗口、前台是谁 */
async function scene() {
  let windows;
  try {
    windows = await appWindows();
  } catch (error) {
    windows = `（窗口枚举失败：${error.message}）`;
  }
  return `窗口=${JSON.stringify(windows)} 前台=${foregroundInfo()}`;
}

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

function near(actual, expected, tolerance, message) {
  if (Math.abs(actual - expected) > tolerance) {
    throw new Error(`${message}：实际 ${actual}，期望 ${expected}（允许误差 ${tolerance}）`);
  }
}

async function waitFor(probe, timeoutMs, label) {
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

const pad = (n) => String(n).padStart(2, "0");
const ymd = (date) => `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;

function shiftDays(dateText, days) {
  const [y, m, d] = dateText.split("-").map(Number);
  return ymd(new Date(y, m - 1, d + days));
}

/** 默认作息（周一到周五）下当月有几个工作日 */
function weekdaysInMonth(year, month) {
  let count = 0;
  for (let day = 1, last = new Date(year, month, 0).getDate(); day <= last; day++) {
    const weekday = new Date(year, month - 1, day).getDay();
    if (weekday >= 1 && weekday <= 5) count++;
  }
  return count;
}

/** 默认作息（9:00–18:00，12:00–13:00 午休）下此刻应该处于的状态 */
function expectedState(dateText, now) {
  const [y, m, d] = dateText.split("-").map(Number);
  const weekday = new Date(y, m - 1, d).getDay();
  if (weekday === 0 || weekday === 6) return "rest";
  const date = new Date(now);
  const minutes = date.getHours() * 60 + date.getMinutes();
  if (minutes < 9 * 60) return "before";
  if (minutes < 12 * 60) return "working";
  if (minutes < 13 * 60) return "lunch";
  if (minutes < 18 * 60) return "working";
  return "off";
}

// ─────────────── 准备隔离的便携目录 ───────────────

if (!existsSync(exe)) {
  console.error(`找不到程序：${exe}（先运行 pnpm tauri build）`);
  process.exit(1);
}

const work = mkdtempSync(join(tmpdir(), "oxhorse-e2e-"));
const appDir = join(work, "app");
const outDir = join(work, "out");
mkdirSync(appDir);
mkdirSync(outDir);
const appExe = join(appDir, "OxHorseHarness.exe");
copyFileSync(exe, appExe);
// exe 旁边有 portable.txt 就进入便携模式：数据全部落在 app/data 里
writeFileSync(join(appDir, "portable.txt"), "");
const dataDir = join(appDir, "data");

/** Windows 记录"哪些程序加过托盘图标"的注册表位置 */
const TRAY_KEY = "HKCU\\Control Panel\\NotifyIconSettings";
const TRAY_RECORD = /^HKEY_CURRENT_USER\\Control Panel\\NotifyIconSettings\\\S+/;

/**
 * 删除这次测试在注册表里留下的托盘图标记录。
 * Windows 会为每个加过托盘图标的程序记一条，测试每次都在新的临时目录里运行，不清掉会越积越多。
 */
function cleanupTrayRecords() {
  const prefix = appDir.toLowerCase();
  let key = "";
  for (const line of readReg("query", TRAY_KEY, "/s").split(/\r?\n/)) {
    // 键名里有空格（Control Panel），必须整行匹配，不能在空白处截断
    const record = TRAY_RECORD.exec(line.trim());
    if (record) key = record[0];
    const path = /ExecutablePath\s+REG_SZ\s+(.*)/i.exec(line);
    // 只删"键名完整匹配、且路径确实指向这次测试的临时目录"的记录
    if (key && path && path[1].trim().toLowerCase().startsWith(prefix)) {
      execFileSync("reg", ["delete", key, "/f"], { stdio: "ignore" });
      key = "";
    }
  }
}

/** 等进程退出后删除临时目录（WebView2 的文件会晚一点解锁） */
async function cleanup() {
  for (let attempt = 0; attempt < 10; attempt++) {
    try {
      rmSync(work, { recursive: true, force: true });
      return;
    } catch {
      await sleep(500);
    }
  }
  console.error(`临时目录没能删除：${work}`);
}

console.log(`端到端回归：${exe}`);
console.log(`便携目录：${appDir}\n`);

const child = spawn(appExe, [], {
  cwd: appDir,
  stdio: ["ignore", "ignore", "pipe"],
  env: {
    ...process.env,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
  },
});
let stderr = "";
child.stderr.on("data", (chunk) => {
  stderr += chunk;
});
let exitCode = null;
child.on("exit", (code) => {
  exitCode = code;
});

/** 测试期间页面里抛出的异常 / 错误日志 */
const pageErrors = [];
const onEvent = (method, params) => {
  if (method === "Runtime.exceptionThrown") {
    pageErrors.push(params?.exceptionDetails?.exception?.description ?? params?.exceptionDetails?.text);
  } else if (method === "Log.entryAdded" && params?.entry?.level === "error") {
    pageErrors.push(params.entry.text);
  }
};

let float;

/** 通过悬浮窗页面调用后端命令 */
const invoke = (cmd, args = {}) =>
  cdp.evaluate(
    float,
    `window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`,
  );
const snapshot = () => invoke("get_snapshot");
const getSettings = () => invoke("get_settings");
const patchSettings = async (mutate) => {
  const next = await getSettings();
  mutate(next);
  return invoke("save_settings", { settings: next });
};

try {
  // ─────────────── 启动 ───────────────
  console.log("启动与基础状态");

  float = await waitFor(async () => {
    if (exitCode !== null) {
      throw new Error(`程序启动后就退出了（退出码 ${exitCode}）。是不是已经有一个实例在运行？`);
    }
    const session = await cdp.tryOpen("float", onEvent);
    if (!session) return null;
    if (!(await cdp.evaluate(session, "!!document.querySelector('.fcard, .fmini')"))) {
      session.close();
      return null;
    }
    await session.send("Runtime.enable");
    await session.send("Log.enable");
    return session;
  }, 40000, "悬浮窗就绪");

  await check("便携模式生效，版本号正确", async (done) => {
    const info = await invoke("app_info");
    assert(info.portable === true, "应当以便携模式运行");
    assert(info.version === pkg.version, `版本号应当是 ${pkg.version}`);
    assert(existsSync(join(dataDir, "oxhorse.db")), "便携目录里应当生成数据库文件");
    done(`v${info.version}`);
  });

  await check("首次运行时主面板已打开", async () => {
    // 主面板的页面可能比悬浮窗晚加载一会儿，等它就绪再判断
    let panel;
    try {
      panel = await openWhenReady("panel", "!!document.querySelector('.panel')", 20000, "主面板就绪");
    } catch (error) {
      throw new Error(`${error.message}；此刻的窗口：${JSON.stringify(await cdp.list())}`);
    }
    const shown = await cdp.evaluate(panel, "document.visibilityState");
    panel.close();
    assert(shown === "visible", `主面板应当可见，实际 ${shown}`);
  });

  await check("默认配置正确", async () => {
    const s = await getSettings();
    assert(s.salary.amount === 10000 && s.salary.kind === "monthly", "默认月薪应为 10000");
    assert(s.schedule.start === "09:00" && s.schedule.end === "18:00", "默认作息 9:00–18:00");
    assert(s.display.form === "card" && s.payday.day === 10, "默认卡片形态、10 号发薪");
    assert(s.monitor.enabled === false, "摸鱼统计默认关闭");
  });

  // ─────────────── 计薪引擎（真实运行） ───────────────
  console.log("计薪引擎");

  let snap = await snapshot();
  const paidDays = weekdaysInMonth(
    Number(snap.date.slice(0, 4)),
    Number(snap.date.slice(5, 7)),
  );
  const perSecond = 10000 / paidDays / 28800;

  await check("每秒薪 = 月薪 ÷ 当月排班天数 ÷ 计薪秒数", async (done) => {
    near(snap.perSecond, perSecond, 1e-9, "每秒薪不对");
    const summary = await invoke("salary_summary");
    assert(summary.paidDays === paidDays, `计薪天数应为 ${paidDays}`);
    near(summary.hourly, 10000 / paidDays / 8, 1e-6, "时薪不对");
    done(`本月 ${paidDays} 个工作日，每秒 ${snap.perSecond.toFixed(6)}`);
  });

  await check("金额与已计薪秒数自洽", async () => {
    const expected =
      snap.workSeconds * snap.perSecond +
      snap.overtimeSeconds * snap.perSecond * (snap.overtimeMultiplier ?? 1);
    near(snap.earned, expected, 0.01, "已赚金额与秒数对不上");
    assert(snap.earned >= 0 && snap.progress >= 0 && snap.progress <= 1, "数值越界");
  });

  await check("状态与当前时刻吻合", async (done) => {
    const expected = expectedState(snap.date, snap.now);
    assert(snap.state === expected, `应当是「${STATE_LABELS[expected]}」，实际「${STATE_LABELS[snap.state]}」`);
    done(`${snap.date} ${STATE_LABELS[expected]}`);
  });

  await check("悬浮窗显示的状态和金额与引擎一致", async (done) => {
    // 这项只对悬浮卡片成立：如果测试期间被切成了迷你条（双击会切换），先切回来
    if (!(await cdp.evaluate(float, "!!document.querySelector('.fcard')"))) {
      await invoke("set_form", { form: "card" });
    }
    // 页面比引擎最多晚一秒（靠每秒的推送更新）：等胶囊追上引擎当前的状态
    const { state, pill } = await waitFor(async () => {
      const pill = await cdp.evaluate(float, "document.querySelector('.pill')?.textContent.trim() || ''");
      const { state } = await snapshot();
      return pill.startsWith(STATE_LABELS[state]) ? { state, pill } : null;
    }, 6000, "状态胶囊与引擎一致");
    assert(pill.startsWith(STATE_LABELS[state]), `状态胶囊应为「${STATE_LABELS[state]}」，实际「${pill}」`);
    const shown = await cdp.evaluate(float, "document.querySelector('.money')?.getAttribute('aria-label')");
    // 页面上的数字可能比刚取的快照晚 1–2 秒
    const current = await snapshot();
    const lowest = current.earned - current.perSecond * 3;
    const highest = current.earned + current.perSecond * 3;
    const value = Number(shown.replace(/[^\d.-]/g, ""));
    assert(value >= lowest - 0.01 && value <= highest + 0.01, `悬浮窗显示 ${shown}，引擎算出 ${current.earned.toFixed(2)}`);
  });

  await check("心跳在走，数字每秒刷新", async (done) => {
    const first = await snapshot();
    await sleep(2200);
    const second = await snapshot();
    assert(second.now - first.now >= 1500, "快照的时间戳没有推进");
    if (first.state === "working") {
      assert(second.earned > first.earned, "上班中金额应当持续上涨");
    }
    // 悬浮窗页面得真的每秒收到一次。曾经因为"过了多久"截成整秒，隔一次才够一秒，变成两秒一刷
    const updates = await cdp.evaluate(
      float,
      `(async () => {
        const read = () => document.querySelector('#app').__vue_app__.config.globalProperties.$pinia.state.value.live.snap.now
        let last = read()
        let changes = 0
        const end = Date.now() + 5200
        while (Date.now() < end) {
          await new Promise((resolve) => setTimeout(resolve, 20))
          if (read() !== last) { last = read(); changes += 1 }
        }
        return changes
      })()`,
    );
    assert(updates >= 4, `悬浮窗 5 秒里只刷新了 ${updates} 次，应当每秒一次`);
    done(`悬浮窗 5 秒里刷新了 ${updates} 次`);
  });

  await check("改工资立即生效：月薪翻倍，每秒薪翻倍", async () => {
    await patchSettings((s) => {
      s.salary.amount = 20000;
    });
    await sleep(1500);
    const changed = await snapshot();
    near(changed.perSecond, perSecond * 2, 1e-9, "改工资后每秒薪没有翻倍");
    const saved = JSON.parse(readFileSync(join(dataDir, "settings.json"), "utf8"));
    assert(saved.salary.amount === 20000, "配置没有写进 settings.json");
    await patchSettings((s) => {
      s.salary.amount = 10000;
    });
    await sleep(1500);
    near((await snapshot()).perSecond, perSecond, 1e-9, "恢复后每秒薪不对");
  });

  await check("非法取值会被纠正", async () => {
    const back = await patchSettings((s) => {
      s.payday.day = 40;
      s.display.scale = 9;
      s.salary.decimals = 99;
    });
    assert(back.payday.day === 28, `发薪日应被限制到 28，实际 ${back.payday.day}`);
    assert(back.display.scale === 1.5, `缩放应被限制到 1.5，实际 ${back.display.scale}`);
    assert(back.salary.decimals === 6, `小数位应被限制到 6，实际 ${back.salary.decimals}`);
    await patchSettings((s) => {
      s.payday.day = 10;
      s.display.scale = 1;
      s.salary.decimals = 2;
    });
  });

  await check("把今天标记为请假：状态变为请假中、金额为 0", async () => {
    const today = (await snapshot()).date;
    try {
      await patchSettings((s) => {
        s.schedule.dayOverrides[today] = "leave";
      });
      const onLeave = await waitFor(async () => {
        const current = await snapshot();
        return current.state === "leave" ? current : null;
      }, 5000, "进入请假状态");
      assert(onLeave.earned === 0, "请假不应计薪");
      // 不能"胶囊有字就算数"：改完配置到下一次推送之间，胶囊还停在上一个状态
      let pill = "";
      await waitFor(async () => {
        pill = await cdp.evaluate(float, "document.querySelector('.pill')?.textContent.trim() || ''");
        return pill.startsWith("请假中");
      }, 5000, "悬浮窗显示请假中").catch((error) => {
        throw new Error(`${error.message}；胶囊显示「${pill}」`);
      });
    } finally {
      // 不管上面有没有失败都取消标记，免得影响后面的检查
      await patchSettings((s) => {
        delete s.schedule.dayOverrides[today];
      });
    }
    await waitFor(async () => (await snapshot()).state !== "leave", 5000, "取消标记后恢复原状态");
  });

  await check("发薪日周期合理", async (done) => {
    const s = await snapshot();
    assert(s.daysToPayday >= 0 && s.daysToPayday <= 31, "距发薪天数越界");
    assert(s.periodDay >= 1 && s.periodDay <= s.periodLen, "本期天数越界");
    assert(s.monthExpected > 0 && s.monthEarned >= 0, "月度累计越界");
    if (s.isPayday) assert(s.daysToPayday === 0, "发薪日当天距发薪天数应为 0");
    done(`距发薪 ${s.daysToPayday} 天，本期第 ${s.periodDay} 天`);
  });

  // ─────────────── 悬浮窗 ───────────────
  console.log("悬浮窗");

  await check("切换迷你条：窗口跟着内容收缩，再切回卡片", async (done) => {
    // 界面缩放会改变窗口宽度，这里先归位到 100%，并关掉防窥，宽度才有可比性
    await patchSettings((s) => {
      s.display.scale = 1;
      s.privacy.hideMode = "none";
    });
    // 如果测试期间有人双击过悬浮窗（会切成迷你条），先切回卡片
    if (!(await cdp.evaluate(float, "!!document.querySelector('.fcard')"))) {
      await invoke("set_form", { form: "card" });
    }
    const before = await waitFor(
      () =>
        cdp.evaluate(
          float,
          "document.querySelector('.fcard') && innerWidth > 260 ? innerWidth : 0",
        ),
      6000,
      "悬浮卡片就绪",
    );
    await invoke("set_form", { form: "mini" });
    const mini = await waitFor(
      () => cdp.evaluate(float, "document.querySelector('.fmini') && innerWidth < 220 ? innerWidth : 0"),
      8000,
      "迷你条出现且窗口收缩",
    ).catch(async (error) => {
      throw new Error(`${error.message}；此刻窗口：${JSON.stringify(await cdp.list())}`);
    });
    await invoke("set_form", { form: "card" });
    const after = await waitFor(
      () =>
        cdp.evaluate(
          float,
          "document.querySelector('.fcard') && innerWidth > 260 ? innerWidth : 0",
        ),
      6000,
      "卡片出现且窗口恢复",
    );
    assert(Math.abs(after - before) <= 2, `切回卡片后宽度应当恢复：${before} → ${after}`);
    done(`卡片 ${Math.round(before)}px ↔ 迷你条 ${Math.round(mini)}px`);
  });

  await check("防窥模式：**** / Emoji / 模糊 都会替换金额", async () => {
    for (const [mode, selector] of [
      ["mask", ".money__mask"],
      ["emoji", ".money__emoji"],
      ["blur", ".money--blurred"],
    ]) {
      await invoke("set_hide_mode", { mode });
      await waitFor(
        () => cdp.evaluate(float, `!!document.querySelector(${JSON.stringify(selector)})`),
        4000,
        `防窥 ${mode}`,
      );
      assert(
        await cdp.evaluate(float, "!document.querySelector('.fcard__rate')"),
        `防窥 ${mode} 下不应显示时薪`,
      );
    }
    await invoke("set_hide_mode", { mode: "none" });
    await waitFor(() => cdp.evaluate(float, "!!document.querySelector('.odometer')"), 4000, "恢复正常显示");
  });

  await check("鼠标穿透可以开关", async () => {
    assert((await invoke("toggle_click_through")) === true, "开启后应返回 true");
    assert((await invoke("toggle_click_through")) === false, "关闭后应返回 false");
  });

  await check("右键菜单能弹出并关闭", async (done) => {
    await invoke("open_float_menu", { x: 600, y: 400 });
    const menu = await waitFor(() => cdp.tryOpen("menu"), 8000, "菜单窗口");
    const items = await cdp.evaluate(
      menu,
      "[...document.querySelectorAll('.fmenu__item')].map((e) => e.textContent.trim())",
    );
    menu.close();
    assert(items.some((text) => text.includes("设置")), "菜单里应当有「设置」");
    assert(items.some((text) => text.includes("退出")), "菜单里应当有「退出」");
    await invoke("close_float_menu");
    await waitFor(
      async () => {
        const still = await cdp.tryOpen("menu");
        still?.close();
        return !still;
      },
      5000,
      "菜单关闭",
    );
    done(`${items.length} 个菜单项`);
  });

  await check("右键菜单里可以直接把今天标记为请假 / 补班，再取消", async (done) => {
    const before = await snapshot();
    const [y, m, d] = before.date.split("-").map(Number);
    const workday = new Date(y, m - 1, d).getDay() % 6 !== 0;
    const openMenuAndClick = async (text) => {
      await invoke("open_float_menu", { x: 600, y: 400 });
      const menu = await waitFor(() => cdp.tryOpen("menu"), 8000, "菜单窗口");
      const found = await cdp.evaluate(
        menu,
        `(() => {
          const chip = [...document.querySelectorAll('.fmenu__chip')].find(
            (e) => e.textContent.trim() === ${JSON.stringify(text)},
          );
          if (!chip) return false;
          chip.click();
          return true;
        })()`,
      );
      menu.close();
      assert(found, `菜单里找不到「${text}」`);
      await waitFor(
        async () => {
          const still = await cdp.tryOpen("menu");
          still?.close();
          return !still;
        },
        5000,
        "菜单关闭",
      );
    };
    await openMenuAndClick(workday ? "今天请假" : "今天补班");
    await sleep(1500);
    const marked = await snapshot();
    if (workday) {
      assert(marked.state === "leave", `标记后应为请假中，实际 ${STATE_LABELS[marked.state]}`);
    } else {
      assert(marked.state !== "rest", "标记补班后不应再是休息中");
    }
    await openMenuAndClick(workday ? "取消今天的请假" : "取消今天的补班");
    await sleep(1500);
    const restored = await snapshot();
    assert(
      restored.state === before.state,
      `取消后应恢复为 ${STATE_LABELS[before.state]}，实际 ${STATE_LABELS[restored.state]}`,
    );
    done(workday ? "今天请假 → 取消" : "今天补班 → 取消");
  });

  await check("悬浮窗可以隐藏再显示", async () => {
    assert((await invoke("toggle_float_visible")) === false, "隐藏后应返回 false");
    try {
      await waitFor(async () => !(await floatVisibleOnScreen()), 5000, "悬浮窗隐藏");
    } catch (error) {
      throw new Error(`隐藏后悬浮窗仍然可见；现场：${await scene()}`);
    }
    assert((await invoke("toggle_float_visible")) === true, "显示后应返回 true");
    try {
      await waitFor(() => floatVisibleOnScreen(), 5000, "悬浮窗重新显示");
    } catch (error) {
      throw new Error(`重新显示后悬浮窗不可见；现场：${await scene()}`);
    }
  });

  await check("窗口收起来后页面里的动画跟着暂停，再露面时恢复", async (done) => {
    // WebView 不知道窗口被 hide() 了，动画会照常逐帧跑：收起来的窗口靠这个记号把动画停掉
    const hidden = (session) =>
      cdp.evaluate(session, "document.documentElement.classList.contains('window-hidden')");
    // 只数 animation（一直在跑的那种），过渡本来就是一闪而过的
    const running = (session) =>
      cdp.evaluate(
        session,
        "document.getAnimations().filter((a) => a.playState === 'running' && a.constructor.name === 'CSSAnimation').length",
      );

    assert((await hidden(float)) === false, "显示着的悬浮窗不应当带着'已隐藏'的记号");
    await invoke("toggle_float_visible");
    await waitFor(async () => (await hidden(float)) === true, 5000, "悬浮窗隐藏后动画没有暂停");
    assert((await running(float)) === 0, "悬浮窗隐藏后还有动画在跑");
    await invoke("toggle_float_visible");
    await waitFor(async () => (await hidden(float)) === false, 5000, "悬浮窗显示后动画没有恢复");

    await invoke("open_panel");
    const panel = await cdp.tryOpen("panel");
    assert(panel, "找不到主面板窗口");
    try {
      await waitFor(async () => (await hidden(panel)) === false, 5000, "主面板显示着却带着'已隐藏'的记号");
      await cdp.evaluate(panel, "window.__TAURI_INTERNALS__.invoke('hide_panel')");
      await waitFor(async () => (await hidden(panel)) === true, 5000, "主面板收起后动画没有暂停");
      assert((await running(panel)) === 0, "主面板收起后还有动画在跑");
      await invoke("open_panel");
      await waitFor(async () => (await hidden(panel)) === false, 5000, "主面板打开后动画没有恢复");
    } finally {
      panel.close();
    }
    done("悬浮窗和主面板都是：隐藏时打上记号，显示时去掉");
  });

  // ─────────────── 数据 ───────────────
  console.log("数据与文件");

  await check("历史记录已自动补全最近两个月", async (done) => {
    const today = (await snapshot()).date;
    const rows = await invoke("get_daily", { from: shiftDays(today, -69), to: shiftDays(today, -1) });
    assert(rows.length >= 69, `应有至少 69 天的记录，实际 ${rows.length}`);
    for (const row of rows) {
      assert(typeof row.date === "string" && typeof row.earned === "number", "记录格式不对");
      assert(["full", "partial", "rest", "leave"].includes(row.status), `未知状态 ${row.status}`);
    }
    const rest = rows.find((row) => new Date(`${row.date}T12:00:00`).getDay() === 0);
    assert(rest && rest.earned === 0 && rest.status === "rest", "周日应当是休息、收入为 0");
    done(`${rows.length} 天`);
  });

  await check("导出文件（CSV 导出用的通道）", async () => {
    const path = join(outDir, "test.csv");
    await invoke("write_text_file", { path, content: "日期,收入\r\n2026-12-10,434.78\r\n" });
    assert(readFileSync(path, "utf8").includes("434.78"), "写出的文件内容不对");
  });

  await check("加密备份：能导出，密码错误打不开，密码正确能恢复", async (done) => {
    const path = join(outDir, "backup.oxhorse");
    const size = await invoke("export_backup", { path, password: "e2e-pass" });
    assert(size > 100, "备份文件太小");
    let rejected = false;
    try {
      await invoke("import_backup", { path, password: "wrong-pass" });
    } catch {
      rejected = true;
    }
    assert(rejected, "密码错误时不应当能导入");
    const summary = await invoke("import_backup", { path, password: "e2e-pass" });
    assert(summary.days >= 69, `恢复后应当有历史记录，实际 ${summary.days} 天`);
    done(`${(size / 1024).toFixed(1)} KB`);
  });

  await check("日志只写在本地，且不包含工资数字", async () => {
    const log = readFileSync(join(dataDir, "logs", "oxhorse.log"), "utf8");
    assert(log.includes("启动"), "日志里应当有启动记录");
    assert(!log.includes("10000"), "日志里不应当出现工资数额");
    assert(!log.includes("password"), "日志里不应当出现密码");
  });

  await check("昨日账单 / 周报月报：第一次运行不补弹，并且记下这一期", async (done) => {
    const today = (await snapshot()).date;
    const panel = await cdp.tryOpen("panel");
    assert(panel, "找不到主面板窗口");
    const run = (cmd) =>
      cdp.evaluate(panel, `window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)})`);
    // 主面板第一次打开时已经取过一次：再取什么都没有
    const briefs = await run("take_period_briefs");
    const yesterdayRecord = await run("take_yesterday_brief");
    panel.close();
    assert(briefs && briefs.week === false && briefs.month === false, "第一次运行不应当弹出周报 / 月报");
    assert(yesterdayRecord === null, "第一次运行不应当弹出昨日账单");
    // 记下了这一期，以后过完一个新的星期 / 月份才会弹
    const s = await getSettings();
    assert(s.system.lastWeekBrief === shiftDays(today, -((new Date(today + "T00:00:00").getDay() + 6) % 7) - 7), `上周一没记下，实际 ${s.system.lastWeekBrief}`);
    const lastMonth = new Date(today.slice(0, 4), today.slice(5, 7) - 2, 1);
    const lastMonthKey = `${lastMonth.getFullYear()}-${pad(lastMonth.getMonth() + 1)}`;
    assert(s.system.lastMonthBrief === lastMonthKey, `上个月没记下，实际 ${s.system.lastMonthBrief}`);
    assert(s.system.lastBriefDate === today, "没记下今天的账单已经处理过");
    done("都不弹，这一期已记下");
  });

  await check("带薪摸鱼：过去的日子能算出时长和收入", async (done) => {
    const today = (await snapshot()).date;
    const rows = await invoke("get_daily", { from: shiftDays(today, -7), to: shiftDays(today, -1) });
    let seconds = 0;
    let earned = 0;
    for (const row of rows) {
      const fish = await invoke("paid_fish", { date: row.date });
      assert(fish.seconds >= 0 && fish.income >= 0, `${row.date} 的数值为负`);
      assert(fish.seconds === row.fishSeconds, `${row.date} 的摸鱼时长和日报对不上`);
      // 休息日、请假日没有计薪时段，不会产生摸鱼收入
      if (row.status === "rest" || row.status === "leave") {
        assert(fish.income === 0, `${row.date} 不是工作日，却有摸鱼收入`);
      }
      seconds += fish.seconds;
      earned += fish.income;
    }
    done(`最近 7 天带薪摸鱼 ${Math.round(seconds / 60)} 分钟，折合 ${earned.toFixed(2)}`);
  });

  await check("界面语言：设置能保存，非法写法回落为跟随系统", async (done) => {
    const changed = await patchSettings((s) => {
      s.system.language = "en-US";
    });
    assert(changed.system.language === "en-US", "语言设置没有保存");
    await waitFor(() => cdp.evaluate(float, "document.documentElement.lang === 'en'"), 5000, "悬浮窗切成英文");
    // 提醒气泡的文字由后端翻译：把今天标成休息日，会弹一条"今天是休息日"，看看是不是英文
    const today = (await snapshot()).date;
    try {
      await patchSettings((s) => {
        s.reminder.restDay = true;
        s.schedule.dayOverrides[today] = "rest";
      });
      const toast = await waitFor(async () => {
        const session = await cdp.tryOpen("toast");
        if (!session) return null;
        const text = await cdp.evaluate(
          session,
          "document.querySelector('.toast')?.textContent.replace(/\\s+/g, ' ').trim() || ''",
        );
        session.close();
        return text || null;
      }, 8000, "休息日提醒气泡");
      assert(/Day off/i.test(toast), `英文界面下气泡应当是英文，实际「${toast}」`);
    } finally {
      // 不管上面有没有失败都取消标记，免得影响后面的检查
      await patchSettings((s) => {
        delete s.schedule.dayOverrides[today];
        s.reminder.restDay = false;
      });
    }
    // 换语言时托盘菜单会整个重建一遍：不该失败
    const log = await invoke("read_log_tail");
    assert(!log.includes("重建托盘菜单失败"), "重建托盘菜单失败了");
    await patchSettings((s) => {
      s.system.language = "klingon";
    });
    const fixed = await getSettings();
    assert(fixed.system.language === "system", `不认识的语言应当回落为 system，实际 ${fixed.system.language}`);
    await waitFor(() => cdp.evaluate(float, "document.documentElement.lang === 'zh-CN'"), 5000, "悬浮窗切回中文");
    done("英文和跟随系统都能切换，提醒气泡跟着换语言，托盘重建没有报错");
  });

  // ─────────────── 摸鱼统计 ───────────────
  console.log("摸鱼统计");

  await check("开启后立刻能记录前台应用时长（不用等落库）", async (done, skipTest) => {
    if (snap.state !== "working") {
      skipTest("当前不在计薪时段，按设计不记录");
      return;
    }
    if (systemIdleSeconds() > 240) {
      skipTest("电脑已闲置超过 4 分钟，按设计不记录离开电脑的时间");
      return;
    }
    // 先把主面板收起来：它正占着前台，而应用自己不会被计入
    await invoke("hide_panel");
    await patchSettings((s) => {
      s.monitor.enabled = true;
    });
    const today = (await snapshot()).date;
    let rows;
    try {
      rows = await waitFor(async () => {
        const list = await invoke("get_app_usage", { date: today });
        return list.length >= 1 ? list : null;
      }, 8000, "记录到前台应用");
    } catch (error) {
      throw new Error(
        `${error.message}；现场：${await scene()}；闲置 ${systemIdleSeconds()} 秒；状态 ${(await snapshot()).state}`,
      );
    } finally {
      await patchSettings((s) => {
        s.monitor.enabled = false;
      });
    }
    const seconds = rows.reduce((sum, row) => sum + row.seconds + row.otSeconds, 0);
    assert(seconds >= 1, `记录时长太短：${seconds} 秒`);
    done(`记录到 ${rows.length} 个应用，共 ${seconds} 秒`);
  });

  // ─────────────── 系统集成 ───────────────
  console.log("系统集成");

  await check("托盘图标已注册", async () => {
    const output = readReg("query", "HKCU\\Control Panel\\NotifyIconSettings", "/s");
    assert(
      output.toLowerCase().includes(appExe.toLowerCase()),
      "注册表里没有这个程序的托盘图标记录",
    );
  });

  await check("重复启动时新实例自动退出，原实例不受影响", async () => {
    const second = spawn(appExe, [], { cwd: appDir, stdio: "ignore" });
    const code = await Promise.race([
      new Promise((resolveCode) => second.on("exit", resolveCode)),
      sleep(15000).then(() => "timeout"),
    ]);
    assert(code !== "timeout", "第二个实例没有退出");
    assert(exitCode === null, "第一个实例不应该退出");
  });

  await check("开机自启：开启时写入注册表启动项，关闭时移除", async () => {
    const runKey = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const read = () => readReg("query", runKey, "/v", "OxHorseHarness");
    // 不动这台电脑上原有的启动项：测完恢复原样
    const original = read().match(/REG_SZ\s+(.*)/)?.[1]?.trim() ?? "";
    try {
      await patchSettings((s) => {
        s.system.autostart = true;
      });
      const enabled = read();
      assert(enabled.includes(appExe), "开启后注册表里应当有本程序的启动项");
      assert(enabled.includes("--autostart"), "启动项应当带上 --autostart 参数");
      await patchSettings((s) => {
        s.system.autostart = false;
      });
      assert(read() === "", "关闭后启动项应当被移除");
    } finally {
      if (original) {
        execFileSync("reg", ["add", runKey, "/v", "OxHorseHarness", "/t", "REG_SZ", "/d", original, "/f"], {
          stdio: "ignore",
        });
      }
    }
  });

  await check("截图隐藏：开启后系统不再把悬浮窗放进截图", async () => {
    assert(floatScreenshotAffinity() === 0, "默认应当允许出现在截图里");
    await patchSettings((s) => {
      s.privacy.excludeScreenshot = true;
    });
    await waitFor(() => floatScreenshotAffinity() === 0x11, 5000, "开启截图隐藏");
    await patchSettings((s) => {
      s.privacy.excludeScreenshot = false;
    });
    await waitFor(() => floatScreenshotAffinity() === 0, 5000, "关闭截图隐藏");
  });

  await check("测试期间页面没有脚本报错", async (done) => {
    const errors = pageErrors.filter(Boolean);
    assert(errors.length === 0, `页面报错 ${errors.length} 条：${errors[0]}`);
    done();
  });

  await check("正常退出，配置保留", async () => {
    await Promise.race([invoke("quit_app").catch(() => {}), sleep(3000)]);
    await waitFor(() => exitCode !== null, 15000, "程序退出");
    assert(exitCode === 0, `退出码应为 0，实际 ${exitCode}`);
    assert(existsSync(join(dataDir, "settings.json")), "退出后配置文件应当还在");
  });
} catch (error) {
  fail("测试流程中断", error instanceof Error ? error.message : String(error));
} finally {
  if (exitCode === null) child.kill();
  await cleanup();
  cleanupTrayRecords();
}

const failed = results.filter((result) => !result.ok);
const skipped = results.filter((result) => result.skipped).length;
console.log(
  `\n${failed.length === 0 ? "全部通过" : "有失败项"}：通过 ${results.length - failed.length - skipped}，跳过 ${skipped}，失败 ${failed.length}`,
);
for (const result of failed) console.log(`  ✗ ${result.name}：${result.why}`);
process.exit(failed.length === 0 ? 0 : 1);
