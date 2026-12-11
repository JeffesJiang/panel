import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import "./index.css";
import "./i18n";
import App from "./App";
import { applyTheme, resolveLanguage, useSettings } from "./stores/settings";

// 在第一次渲染前把主题和语言摆正。`index.html` 里的启动脚本已经着过一次色，这里再确认一遍。
applyTheme(useSettings.getState().theme);
document.documentElement.lang = resolveLanguage(useSettings.getState().language);

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      // 窗口重新获得焦点时不在后台偷偷重扫（NFR-3：空闲时不占 CPU）。要新数据由用户点刷新。
      refetchOnWindowFocus: false,
      retry: 1,
    },
  },
});

const rootElement = document.getElementById("root");
if (!rootElement) {
  throw new Error("SpecPanel needs a #root element to render into");
}

createRoot(rootElement).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <App />
    </QueryClientProvider>
  </StrictMode>,
);
