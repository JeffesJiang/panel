import { afterEach, describe, expect, it } from "vitest";

import { mockMediaQueries } from "../test/matchMedia";
import { applyTheme, resolveLanguage, useSettings } from "./settings";

describe("applyTheme", () => {
  it("深色给 <html> 加上 dark 类，浅色去掉", () => {
    applyTheme("dark");
    expect(document.documentElement).toHaveClass("dark");

    applyTheme("light");
    expect(document.documentElement).not.toHaveClass("dark");
  });

  it("跟随系统时看系统偏好", () => {
    mockMediaQueries((query) => query === "(prefers-color-scheme: dark)");

    applyTheme("system");
    expect(document.documentElement).toHaveClass("dark");

    mockMediaQueries(() => false);
    applyTheme("system");
    expect(document.documentElement).not.toHaveClass("dark");
  });

  it("明确选了主题时不看系统偏好", () => {
    mockMediaQueries(() => true);
    applyTheme("light");
    expect(document.documentElement).not.toHaveClass("dark");
  });
});

describe("useSettings", () => {
  afterEach(() => {
    useSettings.setState({ theme: "system", language: "system", sidebarCollapsed: false });
  });

  it("设置写进 localStorage，重启后还在", () => {
    useSettings.getState().setTheme("dark");

    const stored = JSON.parse(window.localStorage.getItem("specpanel.settings") ?? "{}");
    expect(stored).toMatchObject({ state: { theme: "dark" } });
  });

  it("侧栏可以来回折叠", () => {
    expect(useSettings.getState().sidebarCollapsed).toBe(false);
    useSettings.getState().toggleSidebar();
    expect(useSettings.getState().sidebarCollapsed).toBe(true);
    useSettings.getState().toggleSidebar();
    expect(useSettings.getState().sidebarCollapsed).toBe(false);
  });
});

describe("resolveLanguage", () => {
  it("明确选了语言就用那个", () => {
    expect(resolveLanguage("zh-CN")).toBe("zh-CN");
    expect(resolveLanguage("en")).toBe("en");
  });

  it("跟随系统时，中文系统用中文，其余用英文", () => {
    // jsdom 里 navigator.language 固定是 en-US。
    expect(resolveLanguage("system")).toBe("en");
  });
});
