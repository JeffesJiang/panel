import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";

import App from "./App";
import { useSettings } from "./stores/settings";

// 没跑在 Tauri 里：`fetchModule` 会改用 Rust 侧 mock provider 生成的契约样例（`import.meta.env.DEV` 为真）。

function renderApp() {
  // 明确选中文：默认的「跟随系统」在 jsdom 里会解析成英文（navigator.language 是 en-US）。
  useSettings.setState({ language: "zh-CN" });
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  return render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
}

function navigation(): HTMLElement {
  return screen.getByRole("navigation", { name: "主导航" });
}

describe("App", () => {
  it("启动后进入摘要页，并读到五个模块的数据", async () => {
    renderApp();

    expect(await screen.findByRole("heading", { level: 1, name: "摘要" })).toBeInTheDocument();
    expect(await screen.findByText("Windows 11 Pro")).toBeInTheDocument();
    expect(screen.getByText("AMD Ryzen 7 9800X3D 8-Core Processor")).toBeInTheDocument();
    expect(screen.getByText("32.00 GiB")).toBeInTheDocument();
    expect(screen.getByText("8 核 / 16 线程")).toBeInTheDocument();
    // 显卡：型号后面跟独立显存容量。
    expect(screen.getByText("NVIDIA GeForce RTX 4070")).toBeInTheDocument();
    expect(screen.getByText("独立显存 12.00 GiB")).toBeInTheDocument();
    // 主板：型号，下面一行是厂商、BIOS 版本、发布日期、固件类型。
    expect(screen.getByText("TUF GAMING B850M-PLUS WIFI7")).toBeInTheDocument();
    expect(
      screen.getByText("ASUSTeK COMPUTER INC. · BIOS 1804 · 2026-09-15 · UEFI"),
    ).toBeInTheDocument();
  });

  it("摘要页标明这是演示数据", async () => {
    renderApp();
    expect(await screen.findByText("演示数据")).toBeInTheDocument();
  });

  it("点导航切到内存页，字段逐行列出", async () => {
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "摘要" });

    await userEvent.click(within(navigation()).getByRole("link", { name: "内存" }));

    expect(await screen.findByRole("heading", { level: 1, name: "内存" })).toBeInTheDocument();
    expect(await screen.findByText("物理内存总量")).toBeInTheDocument();
    expect(screen.getByText("可用物理内存")).toBeInTheDocument();
    // 时序要靠 ring0 驱动：M1 按「暂不支持」降级，不带重试按钮。
    expect(screen.getByText("当前版本暂不支持")).toBeInTheDocument();
  });

  it("显卡页：数据是列表，字段逐行列出", async () => {
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "摘要" });

    await userEvent.click(within(navigation()).getByRole("link", { name: "显卡" }));

    expect(await screen.findByRole("heading", { level: 1, name: "显卡" })).toBeInTheDocument();
    expect(await screen.findByText("设备标识")).toBeInTheDocument();
    expect(screen.getByText("10DE:2786")).toBeInTheDocument();
    expect(screen.getByText("厂商")).toBeInTheDocument();
    expect(screen.getByText("NVIDIA")).toBeInTheDocument();
    expect(screen.getByText("12.00 GiB")).toBeInTheDocument();
    // 演示样例里只有一块显卡，所以不显示「显卡 1」这样的分组标题。
    expect(screen.queryByRole("region", { name: "显卡 1" })).not.toBeInTheDocument();
  });

  it("地址栏里的页面会被直接采用", async () => {
    window.location.hash = "#/os";
    renderApp();

    expect(await screen.findByRole("heading", { level: 1, name: "操作系统" })).toBeInTheDocument();
    expect(await screen.findByText("24H2")).toBeInTheDocument();
    expect(screen.getByText("x64")).toBeInTheDocument();
  });

  it("地址栏里的页面不认识时回到摘要页", async () => {
    window.location.hash = "#/totally-unknown";
    renderApp();

    expect(await screen.findByRole("heading", { level: 1, name: "摘要" })).toBeInTheDocument();
  });

  it("主板页：字段逐行列出，布尔值显示成「是 / 否」", async () => {
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "摘要" });

    await userEvent.click(within(navigation()).getByRole("link", { name: "主板" }));

    expect(await screen.findByRole("heading", { level: 1, name: "主板" })).toBeInTheDocument();
    const rows: ReadonlyArray<readonly [string, string]> = [
      ["厂商", "ASUSTeK COMPUTER INC."],
      ["型号", "TUF GAMING B850M-PLUS WIFI7"],
      ["版本", "Rev 1.02"],
      ["序列号", "MB0123456789"],
      ["BIOS 厂商", "American Megatrends Inc."],
      ["BIOS 版本", "1804"],
      ["BIOS 发布日期", "2026-09-15"],
      ["固件类型", "UEFI"],
      ["安全启动", "是"],
    ];
    for (const [label, value] of rows) {
      expect(screen.getByText(label)).toBeInTheDocument();
      expect(screen.getByText(value)).toBeInTheDocument();
    }
    // 序列号是敏感信息：带说明图标。
    expect(screen.getByRole("img", { name: "敏感信息，导出时默认隐藏" })).toBeInTheDocument();
  });

  it("还没交付的页面说明在哪一期交付", async () => {
    window.location.hash = "#/display";
    renderApp();

    expect(await screen.findByRole("heading", { level: 1, name: "显示器" })).toBeInTheDocument();
    expect(screen.getByText(/计划在 M3 交付/)).toBeInTheDocument();
  });

  it("切到深色主题立即生效，并且记住", async () => {
    window.location.hash = "#/settings";
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "设置" });

    await userEvent.click(screen.getByRole("radio", { name: "深色" }));

    expect(document.documentElement).toHaveClass("dark");
    expect(screen.getByRole("radio", { name: "深色" })).toHaveAttribute("aria-checked", "true");
    expect(JSON.parse(window.localStorage.getItem("specpanel.settings") ?? "{}")).toMatchObject({
      state: { theme: "dark" },
    });
  });

  it("切到英文后界面立即换成英文", async () => {
    window.location.hash = "#/settings";
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "设置" });

    await userEvent.click(screen.getByRole("radio", { name: "English" }));

    expect(await screen.findByRole("heading", { level: 1, name: "Settings" })).toBeInTheDocument();
    const mainNavigation = screen.getByRole("navigation", { name: "Main navigation" });
    expect(within(mainNavigation).getByRole("link", { name: "Summary" })).toBeInTheDocument();
    expect(document.documentElement).toHaveAttribute("lang", "en");
  });

  it("主题用方向键也能切", async () => {
    window.location.hash = "#/settings";
    renderApp();
    // 先用鼠标选中「浅色」。单选组只有一个制表位，键盘操作总是从选中项出发。
    await userEvent.click(await screen.findByRole("radio", { name: "浅色" }));

    await userEvent.keyboard("{ArrowRight}");

    expect(screen.getByRole("radio", { name: "深色" })).toHaveFocus();
    expect(screen.getByRole("radio", { name: "深色" })).toHaveAttribute("aria-checked", "true");
    expect(document.documentElement).toHaveClass("dark");
  });

  it("侧栏可以收起成只有图标", async () => {
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "摘要" });

    await userEvent.click(screen.getByRole("button", { name: "收起侧栏" }));

    const expand = await screen.findByRole("button", { name: "展开侧栏" });
    expect(expand).toBeInTheDocument();
    // 收起后链接的文字不渲染，名称来自 aria-label。
    expect(within(navigation()).getByRole("link", { name: "处理器" })).toHaveAttribute(
      "title",
      "处理器",
    );
  });

  it("浏览器里不显示窗口按钮（最小化 / 最大化 / 关闭）", async () => {
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "摘要" });

    expect(screen.getByText("SpecPanel")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "最小化" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "关闭" })).not.toBeInTheDocument();
  });

  it("第一个制表位是「跳到主要内容」", async () => {
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "摘要" });

    await userEvent.tab();

    expect(screen.getByRole("button", { name: "跳到主要内容" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("main")).toHaveFocus();
  });
});
