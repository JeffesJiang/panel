import { create } from "zustand";
import { persist } from "zustand/middleware";

export type Theme = "system" | "dark" | "light";
export type Language = "zh-CN" | "en";
/** `"system"` 表示跟随系统语言。 */
export type LanguageSetting = "system" | Language;

interface SettingsState {
  theme: Theme;
  language: LanguageSetting;
  sidebarCollapsed: boolean;
  setTheme: (theme: Theme) => void;
  setLanguage: (language: LanguageSetting) => void;
  toggleSidebar: () => void;
}

/** 跟随系统语言：中文系统用简体中文，其余用英文。 */
export function resolveLanguage(setting: LanguageSetting): Language {
  if (setting !== "system") {
    return setting;
  }
  return navigator.language.toLowerCase().startsWith("zh") ? "zh-CN" : "en";
}

/** 把主题设置应用到文档上：深色时给 `<html>` 加上 `dark` 类。 */
export function applyTheme(theme: Theme): void {
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const dark = theme === "dark" || (theme === "system" && prefersDark);
  document.documentElement.classList.toggle("dark", dark);
}

export const useSettings = create<SettingsState>()(
  persist(
    (set) => ({
      theme: "system",
      language: "system",
      sidebarCollapsed: false,
      setTheme: (theme) => set({ theme }),
      setLanguage: (language) => set({ language }),
      toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
    }),
    // `index.html` 里有一段启动脚本直接读这个键来提前着色，改名时要一起改。
    { name: "specpanel.settings" },
  ),
);
