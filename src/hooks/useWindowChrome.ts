import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useState } from "react";

import { detectBackend } from "../lib/hal/bridge";

export interface WindowChrome {
  /** 运行在 Tauri 应用里（而不是浏览器）？ */
  inApp: boolean;
  /** 用不用自绘标题栏。系统自己画了外框（降级方案，需求文档 R6）时就不用。 */
  customTitleBar: boolean;
  maximized: boolean;
  minimize: () => void;
  toggleMaximize: () => void;
  close: () => void;
}

/** 窗口操作失败时记到控制台。界面不用为此弹窗：用户会直接看到窗口没动。 */
function reportFailure(action: string) {
  return (error: unknown) => {
    console.error(`Window action "${action}" failed`, error);
  };
}

/**
 * 自绘标题栏要用的窗口状态和操作（FR-14-4）。
 *
 * 一开始按「没有系统外框」处理——这正是 `tauri.conf.json` 里的配置，这样应用启动时
 * 标题栏不会先消失再出现。真读到有外框（降级为系统标题栏）时再把自己藏起来。
 */
export function useWindowChrome(): WindowChrome {
  const inApp = detectBackend() === "tauri";
  const [decorated, setDecorated] = useState(false);
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!inApp) {
      return;
    }
    let disposed = false;
    const appWindow = getCurrentWindow();
    // 读不到就保持默认值：标题栏照常显示，只是最大化按钮的状态可能不准。
    const ignore = () => undefined;
    const readMaximized = () => {
      void appWindow
        .isMaximized()
        .then((value) => {
          if (!disposed) {
            setMaximized(value);
          }
        })
        .catch(ignore);
    };

    void appWindow
      .isDecorated()
      .then((value) => {
        if (!disposed) {
          setDecorated(value);
        }
      })
      .catch(ignore);
    readMaximized();

    const unlistenPromise = appWindow.onResized(() => readMaximized());
    return () => {
      disposed = true;
      void unlistenPromise
        .then((unlisten) => unlisten())
        .catch(() => undefined);
    };
  }, [inApp]);

  const minimize = useCallback(
    () => void getCurrentWindow().minimize().catch(reportFailure("minimize")),
    [],
  );
  const toggleMaximize = useCallback(
    () => void getCurrentWindow().toggleMaximize().catch(reportFailure("toggleMaximize")),
    [],
  );
  const close = useCallback(
    () => void getCurrentWindow().close().catch(reportFailure("close")),
    [],
  );

  return {
    inApp,
    // 浏览器里也画标题栏（只是没有窗口按钮），方便在浏览器里开发界面时看到完整的布局。
    customTitleBar: !inApp || !decorated,
    maximized,
    minimize,
    toggleMaximize,
    close,
  };
}
