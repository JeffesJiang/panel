import { Copy, Minus, Square, X } from "lucide-react";
import type { ComponentProps } from "react";
import { useTranslation } from "react-i18next";

import type { WindowChrome } from "../hooks/useWindowChrome";
import { cx } from "../lib/cx";

interface TitleBarProps {
  chrome: WindowChrome;
}

/**
 * 自绘标题栏（FR-14-4）。系统外框在 `tauri.conf.json` 里用 `decorations: false` 关掉了。
 *
 * 整条都是拖动区：`data-tauri-drag-region="deep"` 让子树里任意位置都能拖动窗口，
 * 拖动的落点由系统处理，所以拖到屏幕边缘会触发贴靠；双击由 Tauri 切换最大化。
 * 最小化 / 最大化 / 关闭三个按钮是 `<button>`，Tauri 不会把它们当成拖动区。
 */
export function TitleBar({ chrome }: TitleBarProps) {
  const { t } = useTranslation();

  return (
    <header
      data-tauri-drag-region="deep"
      className="flex h-10 shrink-0 items-stretch border-b border-line bg-surface select-none"
    >
      <div className="flex min-w-0 flex-1 items-center gap-2 pl-3">
        <img src="/favicon.svg" alt="" className="size-4" draggable={false} />
        <span className="truncate text-[13px] font-medium text-ink-muted">{t("app.name")}</span>
      </div>
      {chrome.inApp && (
        <div className="flex items-stretch">
          <CaptionButton onClick={chrome.minimize} label={t("window.minimize")}>
            <Minus className="size-3.5" aria-hidden="true" />
          </CaptionButton>
          <CaptionButton
            onClick={chrome.toggleMaximize}
            label={chrome.maximized ? t("window.restore") : t("window.maximize")}
          >
            {chrome.maximized ? (
              <Copy className="size-3" aria-hidden="true" />
            ) : (
              <Square className="size-3" aria-hidden="true" />
            )}
          </CaptionButton>
          <CaptionButton onClick={chrome.close} label={t("window.close")} variant="close">
            <X className="size-3.5" aria-hidden="true" />
          </CaptionButton>
        </div>
      )}
    </header>
  );
}

interface CaptionButtonProps extends ComponentProps<"button"> {
  label: string;
  variant?: "default" | "close";
}

function CaptionButton({ label, variant = "default", className, ...rest }: CaptionButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={cx(
        "flex w-11 cursor-default items-center justify-center text-ink-muted transition-colors",
        "hover:bg-surface-2 hover:text-ink active:bg-line",
        variant === "close" &&
          "hover:bg-danger hover:text-danger-contrast active:bg-danger active:text-danger-contrast",
        className,
      )}
      {...rest}
    />
  );
}
