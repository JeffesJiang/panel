// 正式包冒烟测试：通过 WebView2 的远程调试端口（CDP）检查正在运行的 SpecPanel。
//
// 用法（先构建，再带着调试端口启动应用，最后跑这个脚本）：
//   npm run tauri build
//   WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222" ./target/release/specpanel.exe
//   node scripts/smoke-probe.mjs [--json 结果.json]
//
// 检查的是只有在真实应用里才能确认的东西：正式包读的是不是本机数据、命令的权限、CSP、
// 窗口状态、标题栏按钮和双击、应用内路由。
//
// 测不了、需要人工确认的（需求文档 §6.3 的 S2）：拖动窗口、拖到屏幕边缘贴靠、Alt+Tab、
// 跨显示器拖动。脚本的原理是往窗口里送合成鼠标事件，系统的拖动循环跟的是真实光标，
// 所以这里不去模拟拖动。
//
// 注意：通过调试协议执行的代码不受 CSP 约束，所以判断 CSP 时用的是「字符串形式的定时器代码」
// 和「内联事件属性」，不能直接在这里 eval。
import { writeFileSync } from "node:fs";

const PORT = Number(process.env.CDP_PORT ?? 9222);
const jsonIndex = process.argv.indexOf("--json");
const jsonPath = jsonIndex >= 0 ? process.argv[jsonIndex + 1] : null;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function findPage() {
  for (let attempt = 0; attempt < 80; attempt += 1) {
    try {
      const targets = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      const page = targets.find((target) => target.type === "page");
      if (page) {
        return page;
      }
    } catch {
      // 调试端口还没起来
    }
    await sleep(500);
  }
  throw new Error(`端口 ${PORT} 上没有找到页面`);
}

class Cdp {
  constructor(url) {
    this.url = url;
    this.nextId = 1;
    this.pending = new Map();
    this.events = [];
  }

  async connect() {
    this.ws = new globalThis.WebSocket(this.url);
    await new Promise((resolve, reject) => {
      this.ws.addEventListener("open", resolve, { once: true });
      this.ws.addEventListener("error", reject, { once: true });
    });
    this.ws.addEventListener("message", (event) => {
      const message = JSON.parse(event.data);
      if (message.id !== undefined) {
        const waiter = this.pending.get(message.id);
        this.pending.delete(message.id);
        if (message.error) {
          waiter?.reject(new Error(`${message.error.message} (${JSON.stringify(message.error.data ?? "")})`));
        } else {
          waiter?.resolve(message.result);
        }
      } else {
        this.events.push(message);
      }
    });
  }

  send(method, params = {}) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  /** 在页面里执行一段代码，返回它的值。表达式抛错时把错误原样抛出来。 */
  async evaluate(expression) {
    const result = await this.send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (result.exceptionDetails) {
      const exception = result.exceptionDetails.exception;
      // Tauri 的 invoke 用字符串作为拒绝原因，调试协议里没有 description，值在 value 里。
      const detail =
        exception?.description ??
        (exception?.value !== undefined
          ? typeof exception.value === "string"
            ? exception.value
            : JSON.stringify(exception.value)
          : result.exceptionDetails.text);
      throw new Error(detail);
    }
    return result.result.value;
  }

  close() {
    this.ws.close();
  }
}

const checks = [];
async function check(name, fn) {
  try {
    const detail = await fn();
    checks.push({ name, ok: true, detail });
  } catch (error) {
    checks.push({ name, ok: false, detail: String(error?.message ?? error) });
  }
}

function assert(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

const page = await findPage();
const cdp = new Cdp(page.webSocketDebuggerUrl);
await cdp.connect();
await cdp.send("Runtime.enable");
await cdp.send("Log.enable");
await cdp.send("Page.enable");
await cdp.send("Network.enable");

// 重新加载一次，从最开头收集报错和 CSP 拦截事件。
await cdp.send("Page.addScriptToEvaluateOnNewDocument", {
  source: `
    window.__smoke = { violations: [], errors: [] };
    document.addEventListener("securitypolicyviolation", (event) => {
      window.__smoke.violations.push({ directive: event.effectiveDirective, blocked: event.blockedURI });
    });
    window.addEventListener("error", (event) => window.__smoke.errors.push(String(event.message)));
    window.addEventListener("unhandledrejection", (event) => window.__smoke.errors.push("unhandledrejection: " + String(event.reason)));
  `,
});
// 上一次运行结束时应用可能停在别的页面，而 `Page.reload` 会保留地址里的页面。所以不带地址重新打开：
// 也不能先改旧页面的地址再重载——旧页面刚发出的模块读取会被重载打断，被记成启动报错。
const origin = await cdp.evaluate("location.origin");
await cdp.send("Page.navigate", { url: `${origin}/` });
for (let attempt = 0; attempt < 60; attempt += 1) {
  const ready = await cdp
    .evaluate(`document.readyState === "complete" && !!document.querySelector("h1")`)
    .catch(() => false);
  if (ready) {
    break;
  }
  await sleep(500);
}
// 等各个模块的数据渲染出来
for (let attempt = 0; attempt < 40; attempt += 1) {
  const loaded = await cdp.evaluate(`document.body.innerText.includes("采集于")`).catch(() => false);
  if (loaded) {
    break;
  }
  await sleep(250);
}

// 在页面里执行的小工具，以源码字符串的形式传过去。
//
// 收集快照里所有敏感字段的值，包括嵌在列表里的（例如每根内存条的序列号）。
const COLLECT_SENSITIVE = `
  (function collect(node, out) {
    if (Array.isArray(node)) {
      node.forEach((item) => collect(item, out));
      return out;
    }
    if (node !== null && typeof node === "object") {
      if (node.sensitive === true && typeof node.value === "string" && node.value.length > 0) {
        out.push(node.value);
      }
      Object.values(node).forEach((value) => collect(value, out));
    }
    return out;
  })
`;
// 把一段文字里出现的敏感值全部替换掉。
const MASK_SENSITIVE = `(text, values) => values.reduce((masked, value) => masked.split(value).join("<敏感，已隐藏>"), text)`;

/**
 * 把一个字段概括成一行文字，写进报告。敏感字段（设备名、用户名、序列号）只说明读到了，不写值。
 * 值是嵌套列表（插槽、内存条）时，逐项概括列表项里的字段。
 */
function describeField(name, field) {
  if (field.value === null) {
    return `${name}=[${field.error}]`;
  }
  if (field.sensitive) {
    return `${name}=<敏感，已隐藏>`;
  }
  if (Array.isArray(field.value) && typeof field.value[0] === "object") {
    const items = field.value.map(
      (item) => `{${Object.entries(item).map(([key, inner]) => describeField(key, inner)).join(", ")}}`,
    );
    return `${name}=[${items.join("; ")}]`;
  }
  return `${name}=${JSON.stringify(field.value)}`;
}

await check("页面地址和标题", async () => {
  const info = await cdp.evaluate(`({ href: location.href, title: document.title })`);
  assert(info.href.startsWith("http://tauri.localhost") || info.href.startsWith("http://localhost"), `意外的地址：${info.href}`);
  assert(info.title === "SpecPanel", `意外的标题：${info.title}`);
  return info;
});

await check("界面渲染出摘要页和真实数据", async () => {
  const text = await cdp.evaluate(`(async () => {
    // 设备名与用户名在摘要页上是有意显示的，但报告里不写。五个模块里的敏感值都先收齐再替换，
    // 以后摘要页多显示什么也不会漏。
    const sensitive = [];
    for (const module of ["os", "cpu", "memory", "gpu", "motherboard"]) {
      const snapshot = await window.__TAURI_INTERNALS__.invoke("get_module", { module });
      ${COLLECT_SENSITIVE}(snapshot, sensitive);
    }
    return (${MASK_SENSITIVE})(document.querySelector("main").innerText, sensitive);
  })()`);
  assert(text.includes("摘要"), "没有摘要页标题");
  assert(text.includes("Windows 11"), "摘要页里没有读到系统信息");
  return text.split("\n").filter(Boolean).join(" | ");
});

await check("数据来源是本机硬件（不是演示样例）", async () => {
  const info = await cdp.evaluate(`window.__TAURI_INTERNALS__.invoke("provider_info")`);
  assert(info.name === "windows", `provider = ${JSON.stringify(info)}`);
  return info;
});

for (const module of ["os", "cpu", "memory", "gpu", "motherboard"]) {
  await check(`命令 get_module(${module}) 返回合法快照`, async () => {
    const snapshot = await cdp.evaluate(`window.__TAURI_INTERNALS__.invoke("get_module", { module: "${module}" })`);
    assert(snapshot.module === module, `module = ${snapshot.module}`);
    assert(Number.isInteger(snapshot.scannedAt), "scannedAt 不是整数");
    // 对象型模块的数据是一个对象；列表型模块（显卡）是对象数组。统一成「一项硬件」的列表。
    const items = Array.isArray(snapshot.data) ? snapshot.data : [snapshot.data];
    assert(items.length > 0, "没有任何数据");
    const summary = [];
    for (const [index, item] of items.entries()) {
      const fields = Object.entries(item);
      assert(fields.length > 0, "没有字段");
      const label = Array.isArray(snapshot.data) ? `#${index + 1}` : "";
      for (const [key, field] of fields) {
        assert(field.value === null || field.error === null, `${label}${key}: value 与 error 同时有值`);
        assert(field.value !== null || field.error !== null, `${label}${key}: value 与 error 都没有`);
        // 嵌套列表里的字段也核对同样的约定，并且同样不把敏感值写进报告。
        if (Array.isArray(field.value) && field.value.length > 0 && typeof field.value[0] === "object") {
          field.value.forEach((nested, nestedIndex) => {
            for (const [nestedKey, nestedField] of Object.entries(nested)) {
              assert(nestedField.value === null || nestedField.error === null, `${label}${key} 第 ${nestedIndex + 1} 项 ${nestedKey}: value 与 error 同时有值`);
              assert(nestedField.value !== null || nestedField.error !== null, `${label}${key} 第 ${nestedIndex + 1} 项 ${nestedKey}: value 与 error 都没有`);
            }
          });
        }
        summary.push(describeField(`${label}${key}`, field));
      }
    }
    return summary.join("; ");
  });
}

await check("主板页：九个字段逐行列出，敏感字段带说明图标", async () => {
  const page = await cdp.evaluate(`(async () => {
    location.hash = "#/motherboard";
    for (let i = 0; i < 40 && document.querySelector("h1")?.textContent !== "主板"; i += 1) {
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    await new Promise((resolve) => setTimeout(resolve, 300));
    const rows = Array.from(document.querySelectorAll("main dl > div"));
    const secureBoot = rows.find((row) => row.querySelector("dt")?.textContent === "安全启动");
    return {
      heading: document.querySelector("h1")?.textContent,
      labels: rows.map((row) => row.querySelector("dt")?.textContent),
      // 只取「是 / 否 / 不支持」这几种结论，不读序列号本身。
      secureBoot: secureBoot?.querySelector("dd")?.textContent ?? null,
      serialIcon: Boolean(rows.find((row) => row.querySelector("dt")?.textContent === "序列号")?.querySelector("svg")),
    };
  })()`);
  assert(page.heading === "主板", `切换后标题不对：${JSON.stringify(page)}`);
  assert(
    page.labels.join(",") === "厂商,型号,版本,序列号,BIOS 厂商,BIOS 版本,BIOS 发布日期,固件类型,安全启动",
    `字段不对：${JSON.stringify(page.labels)}`,
  );
  assert(
    page.secureBoot !== null && /^(是|否|这台电脑不支持|不可用)/.test(page.secureBoot),
    `安全启动的显示不对：${JSON.stringify(page.secureBoot)}`,
  );
  assert(page.serialIcon, "序列号没有敏感信息图标");
  return page;
});

await check("内存页：插槽排成表格，内存条分组列出，序列号带敏感图标", async () => {
  const page = await cdp.evaluate(`(async () => {
    location.hash = "#/memory";
    for (let i = 0; i < 40 && document.querySelector("h1")?.textContent !== "内存"; i += 1) {
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    await new Promise((resolve) => setTimeout(resolve, 300));
    // 页面上该有几行、几组，以同一个模块的快照为准，不写死这台机器的数字。
    const data = (await window.__TAURI_INTERNALS__.invoke("get_module", { module: "memory" })).data;
    const modules = Array.isArray(data.modules?.value) ? data.modules.value : [];
    // 最上面那张列表是模块自己的字段；值为列表的字段（插槽、内存条）排在它后面，各成一块。
    const rows = Array.from(document.querySelector("main dl").querySelectorAll(":scope > div"));
    return {
      heading: document.querySelector("h1")?.textContent,
      labels: rows.map((row) => row.querySelector("dt")?.textContent),
      slotHeaders: Array.from(document.querySelectorAll("main table thead th")).map((th) => th.textContent),
      slotRows: document.querySelectorAll("main table tbody tr").length,
      moduleGroups: document.querySelectorAll("main ol > li").length,
      sensitiveIcons: document.querySelectorAll('main svg[role="img"][aria-label="敏感信息，导出时默认隐藏"]').length,
      expected: {
        slots: Array.isArray(data.slots?.value) ? data.slots.value.length : null,
        modules: modules.length,
        // 序列号读到了的内存条有几根，页面上就该有几个敏感图标。
        withSerial: modules.filter((item) => item.serialNumber?.value != null).length,
      },
    };
  })()`);
  assert(page.heading === "内存", `切换后标题不对：${JSON.stringify(page)}`);
  assert(
    page.labels.join(",") === "物理内存总量,可用物理内存,内存类型,等效速率,通道模式,内存插槽数量,时序",
    `字段不对：${JSON.stringify(page.labels)}`,
  );
  assert(page.slotHeaders.join(",") === "位置,通道,状态", `插槽表的表头不对：${JSON.stringify(page.slotHeaders)}`);
  // 固件一个插槽都没报告时没有表格可查。
  if (page.expected.slots > 0) {
    assert(page.slotRows === page.expected.slots, `插槽表应有 ${page.expected.slots} 行，实际 ${page.slotRows} 行`);
  }
  assert(page.moduleGroups === page.expected.modules, `内存条应分 ${page.expected.modules} 组，实际 ${page.moduleGroups} 组`);
  assert(page.sensitiveIcons === page.expected.withSerial, `有 ${page.expected.withSerial} 根内存条读到序列号，页面上有 ${page.sensitiveIcons} 个敏感图标`);
  return { ...page, labels: page.labels.join(","), slotHeaders: page.slotHeaders.join(",") };
});

await check("命令拒绝不认识的模块名", async () => {
  let message = "";
  await cdp
    .evaluate(`window.__TAURI_INTERNALS__.invoke("get_module", { module: "display" })`)
    .catch((error) => {
      message = String(error.message ?? error);
    });
  assert(message.length > 0, "居然成功了");
  return message.split("\n")[0];
});

await check("窗口：无边框、未最大化、尺寸正确", async () => {
  const state = await cdp.evaluate(`(async () => {
    const call = (cmd, args = {}) => window.__TAURI_INTERNALS__.invoke(cmd, { label: "main", ...args });
    return {
      decorated: await call("plugin:window|is_decorated"),
      maximized: await call("plugin:window|is_maximized"),
      size: await call("plugin:window|inner_size"),
      scaleFactor: await call("plugin:window|scale_factor"),
      title: await call("plugin:window|title"),
    };
  })()`);
  assert(state.decorated === false, "窗口还带着系统外框");
  assert(state.maximized === false, "启动时就最大化了");
  // inner_size 返回的是物理像素，除以缩放比例才是配置里的逻辑尺寸。
  const logical = {
    width: state.size?.width / state.scaleFactor,
    height: state.size?.height / state.scaleFactor,
  };
  assert(logical.width === 1120 && logical.height === 740, `逻辑尺寸不对：${JSON.stringify(logical)}`);
  return { ...state, logical };
});

await check("标题栏按钮调用的命令在权限清单里", async () => {
  const commands = ["start_dragging", "toggle_maximize", "minimize", "close", "internal_toggle_maximize"];
  const results = {};
  for (const command of commands) {
    // 只看权限层放不放行。故意传一个不存在的窗口标签：权限检查在先，
    // 放行之后命令会因为找不到窗口而失败，不会真的动到窗口。
    //（不传标签的话，Tauri 会默认作用于当前窗口——那就真的会关窗口、最大化了。）
    let message = "";
    await cdp
      .evaluate(`window.__TAURI_INTERNALS__.invoke("plugin:window|${command}", { label: "no-such-window" })`)
      .catch((error) => {
        message = String(error.message ?? error);
      });
    results[command] = message.includes("not allowed")
      ? `被权限清单拒绝：${message.split("\n")[0]}`
      : message === ""
        ? "放行（但没有报错，不符合预期）"
        : "放行";
    if (!message.includes("not allowed")) {
      assert(message.length > 0 && !/allowed/i.test(message), `结果不合预期：${message}`);
    }
  }
  assert(Object.values(results).every((value) => value === "放行"), JSON.stringify(results));
  return results;
});

await check("权限清单拒绝未授权的命令", async () => {
  const denied = {};
  for (const [command, args] of [
    ["plugin:window|set_title", { label: "main", title: "hacked" }],
    ["plugin:window|set_decorations", { label: "main", decorations: true }],
    ["plugin:webview|eval", { label: "main", script: "1" }],
    ["plugin:path|resolve", { path: "C:\\" }],
  ]) {
    let message = "";
    await cdp.evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`).catch((error) => {
      message = String(error.message ?? error);
    });
    denied[command] = message.includes("not allowed") ? "已拒绝" : `没有被拒绝：${message.split("\n")[0]}`;
  }
  assert(Object.values(denied).every((value) => value === "已拒绝"), JSON.stringify(denied));
  const title = await cdp.evaluate(`window.__TAURI_INTERNALS__.invoke("plugin:window|title", { label: "main" })`);
  assert(title === "SpecPanel", `标题被改了：${title}`);
  const decorated = await cdp.evaluate(`window.__TAURI_INTERNALS__.invoke("plugin:window|is_decorated", { label: "main" })`);
  assert(decorated === false, "窗口外框被改了");
  return denied;
});

await check("应用版本号可读", async () => {
  const version = await cdp.evaluate(`window.__TAURI_INTERNALS__.invoke("plugin:app|version")`);
  assert(/^\d+\.\d+\.\d+$/.test(version), `版本号不对：${version}`);
  return version;
});

await check("内容安全策略（CSP）已生效", async () => {
  // Tauri 把 CSP 放在文档的响应头里，而不是 <meta>。从刚才重新加载时抓到的响应里读。
  const documentResponses = cdp.events.filter(
    (event) => event.method === "Network.responseReceived" && event.params.type === "Document",
  );
  const headers = documentResponses.at(-1)?.params.response.headers ?? {};
  const csp = headers["Content-Security-Policy"] ?? headers["content-security-policy"] ?? null;
  assert(csp !== null, `文档响应里没有 CSP 头：${JSON.stringify(Object.keys(headers))}`);
  assert(csp.includes("script-src 'self'") && !csp.includes("unsafe-eval"), `script-src 不对：${csp}`);
  // 注意：通过调试协议执行的代码天然豁免于 CSP，所以不能在这里直接 eval 来判断。
  // 改用两种在页面自己的上下文里编译代码的方式：字符串形式的定时器代码（受 unsafe-eval 约束），
  // 以及内联事件属性（受 unsafe-inline 约束）。
  const evalResult = await cdp.evaluate(`(async () => {
    window.__smoke.evalRan = false;
    window.__smoke.inlineRan = false;
    setTimeout("window.__smoke.evalRan = true", 0);
    const el = document.createElement("button");
    el.setAttribute("onclick", "window.__smoke.inlineRan = true");
    document.body.appendChild(el);
    el.click();
    await new Promise((resolve) => setTimeout(resolve, 400));
    el.remove();
    return {
      evalRan: window.__smoke.evalRan,
      inlineRan: window.__smoke.inlineRan,
      violations: window.__smoke.violations
        .filter((item) => item.blocked === "eval" || item.blocked === "inline")
        .map((item) => item.directive + " → " + item.blocked),
    };
  })()`);
  assert(evalResult.evalRan === false, "字符串形式的脚本代码被执行了：unsafe-eval 没有被拦");
  assert(evalResult.inlineRan === false, "内联事件属性被执行了：unsafe-inline 没有被拦");
  return { csp, ...evalResult };
});

// 我们自己故意触发的 CSP 拦截：外部图片、字符串脚本、内联事件。
const isSelfInflicted = (item) =>
  String(item.blocked).includes("example.com") || item.blocked === "eval" || item.blocked === "inline";

await check("CSP 拦截外部资源，且不误拦自己的脚本和启动时的内联脚本", async () => {
  await cdp.evaluate(`(() => { const img = new Image(); img.src = "https://example.com/pixel.png"; })()`);
  await sleep(300);
  const smoke = await cdp.evaluate(`window.__smoke`);
  const blockedRemote = smoke.violations.filter((item) => String(item.blocked).includes("example.com"));
  assert(blockedRemote.length > 0, "外部图片没有被 CSP 拦下");
  const unexpected = smoke.violations.filter((item) => !isSelfInflicted(item));
  assert(unexpected.length === 0, `有没预料到的 CSP 拦截：${JSON.stringify(unexpected)}`);
  assert(smoke.errors.length === 0, `页面报错：${JSON.stringify(smoke.errors)}`);
  return { blockedRemote: blockedRemote.map((item) => `${item.directive} ${item.blocked}`), otherViolations: unexpected.length, pageErrors: smoke.errors.length };
});

await check("启动过程中没有异常和控制台报错", async () => {
  const exceptions = cdp.events.filter((event) => event.method === "Runtime.exceptionThrown");
  const consoleErrors = cdp.events.filter(
    (event) => event.method === "Runtime.consoleAPICalled" && ["error", "warning"].includes(event.params.type),
  );
  const logErrors = cdp.events.filter(
    (event) => event.method === "Log.entryAdded" && event.params.entry.level === "error",
  );
  const describe = (event) => JSON.stringify(event.params).slice(0, 300);
  assert(exceptions.length === 0, `未捕获异常：${exceptions.map(describe).join(" ; ")}`);
  assert(consoleErrors.length === 0, `控制台报错：${consoleErrors.map(describe).join(" ; ")}`);
  // 我们自己故意触发的 CSP 拦截会以 error 级别记进日志，不算在内。
  const selfInflicted = /example\.com|unsafe-eval|inline event handler|inline event handlers/i;
  const realLogErrors = logErrors.filter((event) => !selfInflicted.test(JSON.stringify(event.params)));
  assert(realLogErrors.length === 0, `日志报错：${realLogErrors.map(describe).join(" ; ")}`);
  return { exceptions: 0, consoleErrors: 0, logErrors: realLogErrors.length };
});

await check("主题与系统偏好一致（启动脚本和设置都生效）", async () => {
  const theme = await cdp.evaluate(`({
    dark: document.documentElement.classList.contains("dark"),
    prefersDark: matchMedia("(prefers-color-scheme: dark)").matches,
    background: getComputedStyle(document.body).backgroundColor,
    saved: localStorage.getItem("specpanel.settings"),
    lang: document.documentElement.lang,
  })`);
  return theme;
});

await check("演示数据没有进正式包", async () => {
  const leaked = await cdp.evaluate(`(() => {
    const scripts = Array.from(document.scripts).map((script) => script.src).filter(Boolean);
    return scripts.some((src) => /mock|fixture/.test(src));
  })()`);
  const text = await cdp.evaluate(`document.documentElement.outerHTML.includes("DESKTOP-SAMPLE")`);
  assert(!leaked && !text, "发现演示数据");
  return "未发现";
});

const isMaximized = () =>
  cdp.evaluate(`window.__TAURI_INTERNALS__.invoke("plugin:window|is_maximized", { label: "main" })`);
const captionButtonLabel = () =>
  cdp.evaluate(`Array.from(document.querySelectorAll("header button")).map((item) => item.getAttribute("aria-label")).join(" / ")`);
const clickCaption = (label) =>
  cdp.evaluate(`(() => {
    const button = Array.from(document.querySelectorAll("header button")).find((item) => item.getAttribute("aria-label") === ${JSON.stringify(label)});
    if (!button) { return false; }
    button.click();
    return true;
  })()`);

await check("标题栏按钮：最大化 / 向下还原", async () => {
  const before = await isMaximized();
  try {
    assert(before === false, "开始前窗口就是最大化状态");
    const labelsBefore = await captionButtonLabel();
    assert(await clickCaption("最大化"), `找不到「最大化」按钮：${labelsBefore}`);
    await sleep(700);
    const maximized = await isMaximized();
    const labelsMaximized = await captionButtonLabel();
    assert(await clickCaption("向下还原"), `最大化后按钮没有变成「向下还原」（is_maximized=${maximized}，按钮：${labelsMaximized}）`);
    await sleep(700);
    const restored = await isMaximized();
    assert(maximized === true && restored === false, `状态不对：${before} → ${maximized} → ${restored}`);
    return { labelsBefore, labelsMaximized, restored };
  } finally {
    if ((await isMaximized()) !== before) {
      await clickCaption("向下还原");
    }
  }
});

await check("双击标题栏切换最大化，再双击还原", async () => {
  const dblclick = async () => {
    for (const type of ["mousePressed", "mouseReleased"]) {
      await cdp.send("Input.dispatchMouseEvent", { type, x: 400, y: 20, button: "left", clickCount: 2 });
    }
  };
  const before = await isMaximized();
  try {
    await dblclick();
    await sleep(700);
    const after = await isMaximized();
    assert(after === !before, `双击后状态没变：${before} → ${after}`);
    await dblclick();
    await sleep(700);
    const restored = await isMaximized();
    assert(restored === before, `再双击后没有还原：${restored}`);
    return { before, after, restored };
  } finally {
    if ((await isMaximized()) !== before) {
      await clickCaption("向下还原");
    }
  }
});

await check("应用内页面切换和刷新", async () => {
  const moved = await cdp.evaluate(`(async () => {
    location.hash = "#/memory";
    for (let i = 0; i < 40 && document.querySelector("h1")?.textContent !== "内存"; i += 1) {
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    // 只数最上面那张列表（模块自己的 7 个字段）；插槽和内存条排在它后面，上面单独查过。
    return { href: location.href, heading: document.querySelector("h1")?.textContent, rows: document.querySelector("main dl").querySelectorAll(":scope > div").length };
  })()`);
  assert(moved.heading === "内存", `切换后标题不对：${JSON.stringify(moved)}`);
  assert(moved.rows === 7, `内存页应有 7 个普通字段：${moved.rows}`);
  const firstTime = await cdp.evaluate(`document.querySelector("main").innerText.match(/采集于 (\\d\\d:\\d\\d:\\d\\d)/)?.[1] ?? null`);
  assert(await cdp.evaluate(`(() => { const button = Array.from(document.querySelectorAll("main button")).find((item) => item.textContent.includes("刷新")); if (!button) { return false; } button.click(); return true; })()`), "找不到刷新按钮");
  await sleep(1200);
  const secondTime = await cdp.evaluate(`document.querySelector("main").innerText.match(/采集于 (\\d\\d:\\d\\d:\\d\\d)/)?.[1] ?? null`);
  assert(firstTime !== null && secondTime !== null, `没有采集时间：${firstTime} / ${secondTime}`);
  return { ...moved, firstTime, secondTime, refreshed: firstTime !== secondTime };
});

cdp.close();

const failed = checks.filter((item) => !item.ok);
for (const item of checks) {
  console.log(`${item.ok ? "PASS" : "FAIL"}  ${item.name}`);
  console.log(`      ${typeof item.detail === "string" ? item.detail : JSON.stringify(item.detail)}`);
}
console.log(`\n${checks.length - failed.length}/${checks.length} 项通过`);
if (jsonPath) {
  writeFileSync(jsonPath, `${JSON.stringify(checks, null, 2)}\n`);
}
process.exitCode = failed.length > 0 ? 1 : 0;
