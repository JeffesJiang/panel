import { useEffect } from "react";

import { applyTheme, type Theme } from "../stores/settings";

/**
 * 把主题设置应用到文档上。选的是「跟随系统」时，系统切换深浅色会立即跟着变。
 */
export function useTheme(theme: Theme): void {
  useEffect(() => {
    applyTheme(theme);
    if (theme !== "system") {
      return;
    }
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => applyTheme("system");
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, [theme]);
}
