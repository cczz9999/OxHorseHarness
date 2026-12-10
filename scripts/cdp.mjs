// @ts-check
/**
 * 开发调试工具：通过 Chrome DevTools Protocol 查看正在运行的牛马搭子窗口。
 *
 * 只依赖 Node 22 自带的 WebSocket，不需要安装任何东西。用法：
 *
 *   node scripts/cdp.mjs list                          列出所有窗口
 *   node scripts/cdp.mjs eval <窗口> '<js 表达式>'       在窗口里执行代码
 *   node scripts/cdp.mjs shot <窗口> <输出.png>          截图
 *
 * <窗口> 是窗口类型：float / menu / panel / flex / toast / celebrate。
 * 启动应用前要设置环境变量打开调试端口：
 *
 *   WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222
 *
 * 可以用环境变量 CDP_PORT、CDP_TIMEOUT_MS 调整端口和超时。
 */
import { writeFileSync } from "node:fs";

import { createCdp, sleep } from "./lib/cdp.mjs";

const cdp = createCdp(
  Number(process.env.CDP_PORT ?? 9222),
  Number(process.env.CDP_TIMEOUT_MS ?? 8000),
);

const [command = "list", ...args] = process.argv.slice(2);

try {
  if (command === "list") {
    for (const item of await cdp.list()) {
      console.log(
        `${item.kind.padEnd(12)} ${`${item.width}x${item.height} @${item.dpr}`.padEnd(16)} ${item.title}`,
      );
    }
  } else if (command === "eval") {
    const session = await cdp.open(args[0]);
    const value = await cdp.evaluate(session, args[1]);
    console.log(typeof value === "string" ? value : JSON.stringify(value, null, 2));
    session.close();
  } else if (command === "shot") {
    const session = await cdp.open(args[0]);
    // 等一小会儿，让滚动和过渡动画停下来
    await sleep(300);
    const shot = await session.send("Page.captureScreenshot", { format: "png" });
    writeFileSync(args[1], Buffer.from(shot.data, "base64"));
    console.log(`已保存 ${args[1]}`);
    session.close();
  } else {
    console.error(`未知命令 ${command}`);
    process.exitCode = 1;
  }
} catch (error) {
  console.error(String(error));
  process.exitCode = 1;
}
