// @ts-check
/**
 * Chrome DevTools Protocol 的最小客户端：连接正在运行的牛马搭子窗口，执行代码、截图。
 * 只依赖 Node 22 自带的 WebSocket，不需要安装任何东西。
 *
 * 被 cdp.mjs（命令行调试）和 e2e.mjs（端到端回归）共用。
 * 启动应用时要打开调试端口：
 *
 *   WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222
 */

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * 创建一个客户端。
 * @param {number} port 调试端口
 * @param {number} timeoutMs 单次执行的超时时间；界面线程卡死时靠它报错而不是一直挂着
 */
export function createCdp(port = 9222, timeoutMs = 8000) {
  /** 所有页面目标 */
  async function targets() {
    const response = await fetch(`http://127.0.0.1:${port}/json`);
    if (!response.ok) {
      throw new Error(`调试端口 ${port} 没有响应，应用启动时带 --remote-debugging-port 了吗？`);
    }
    return response.json();
  }

  /**
   * 连到一个页面，返回 { send, close }。
   * 传入 onEvent(method, params) 可以订阅页面事件，例如脚本报错（需要先 Runtime.enable）。
   */
  function connect(url, onEvent) {
    return new Promise((resolve, reject) => {
      const socket = new WebSocket(url);
      let seq = 0;
      const pending = new Map();
      socket.onopen = () =>
        resolve({
          send(method, params = {}) {
            const id = ++seq;
            socket.send(JSON.stringify({ id, method, params }));
            return new Promise((res, rej) => pending.set(id, { res, rej }));
          },
          close() {
            socket.close();
          },
        });
      socket.onerror = () => reject(new Error(`无法连接 ${url}`));
      socket.onmessage = (event) => {
        const message = JSON.parse(event.data);
        if (message.id === undefined) {
          onEvent?.(message.method, message.params);
          return;
        }
        const job = pending.get(message.id);
        if (!job) return;
        pending.delete(message.id);
        if (message.error) job.rej(new Error(message.error.message));
        else job.res(message.result);
      };
    });
  }

  /** 在页面里执行一段代码（可以是返回 Promise 的表达式），返回它的值 */
  async function evaluate(session, expression) {
    let timer;
    const guard = new Promise((_, reject) => {
      timer = setTimeout(
        () => reject(new Error(`执行超时（${timeoutMs}ms）：界面线程可能卡住了`)),
        timeoutMs,
      );
    });
    try {
      const result = await Promise.race([
        session.send("Runtime.evaluate", {
          expression,
          awaitPromise: true,
          returnByValue: true,
        }),
        guard,
      ]);
      if (result.exceptionDetails) {
        throw new Error(
          result.exceptionDetails.exception?.description ??
            result.exceptionDetails.text,
        );
      }
      return result.result.value;
    } finally {
      clearTimeout(timer);
    }
  }

  /** 当前各个窗口：[{ kind, width, height, dpr, title }] */
  async function list() {
    const windows = [];
    for (const target of await targets()) {
      if (target.type !== "page") continue;
      try {
        const session = await connect(target.webSocketDebuggerUrl);
        const kind = await evaluate(
          session,
          "document.documentElement.dataset.window ?? '(未就绪)'",
        );
        const size = await evaluate(
          session,
          "({ width: innerWidth, height: innerHeight, dpr: devicePixelRatio })",
        );
        windows.push({ kind, ...size, title: target.title });
        session.close();
      } catch {
        // 窗口正在创建或销毁，跳过
      }
    }
    return windows;
  }

  /** 连到指定类型的窗口；不存在时返回 null */
  async function tryOpen(kind, onEvent) {
    for (const target of await targets()) {
      if (target.type !== "page") continue;
      let session;
      try {
        session = await connect(target.webSocketDebuggerUrl, onEvent);
        const actual = await evaluate(
          session,
          "document.documentElement.dataset.window ?? ''",
        );
        if (actual === kind) return session;
      } catch {
        // 这个目标不可用，看下一个
      }
      session?.close();
    }
    return null;
  }

  /** 连到指定类型的窗口；不存在时抛错 */
  async function open(kind, onEvent) {
    const session = await tryOpen(kind, onEvent);
    if (!session) throw new Error(`找不到 ${kind} 窗口`);
    return session;
  }

  return { port, targets, connect, evaluate, list, tryOpen, open };
}
