import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeAll } from "vitest";

import i18n from "../i18n";
import { useSettings } from "../stores/settings";
import { installMatchMediaMock, mockMediaQueries } from "./matchMedia";

installMatchMediaMock();

beforeAll(async () => {
  // 文案断言不依赖跑测试的机器是什么语言。
  await i18n.changeLanguage("zh-CN");
});

afterEach(() => {
  cleanup();
  // Vitest 没有开 globals，测试库不会自己卸载组件；这里顺手把全局状态也复位。
  window.localStorage.clear();
  window.history.replaceState(null, "", "/");
  document.documentElement.classList.remove("dark");
  document.documentElement.removeAttribute("lang");
  useSettings.setState({ theme: "system", language: "system", sidebarCollapsed: false });
  mockMediaQueries(() => false);
});
