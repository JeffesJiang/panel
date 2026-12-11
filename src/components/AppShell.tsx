import type { ReactNode, RefObject } from "react";
import { useTranslation } from "react-i18next";

import type { WindowChrome } from "../hooks/useWindowChrome";
import type { PageId } from "../navigation";
import { Sidebar } from "./Sidebar";
import { TitleBar } from "./TitleBar";

interface AppShellProps {
  page: PageId;
  chrome: WindowChrome;
  /** 侧栏只留图标。 */
  compact: boolean;
  /** 允许用户手动收起 / 展开侧栏。 */
  collapsible: boolean;
  onToggleSidebar: () => void;
  /** 内容区。「跳到主要内容」把键盘焦点移到这里。 */
  contentRef: RefObject<HTMLElement | null>;
  children: ReactNode;
}

/** 整体布局：标题栏在上，下面左边导航、右边内容区（NFR-6）。 */
export function AppShell({
  page,
  chrome,
  compact,
  collapsible,
  onToggleSidebar,
  contentRef,
  children,
}: AppShellProps) {
  const { t } = useTranslation();

  return (
    <div className="flex h-full flex-col bg-bg text-ink">
      {/* 放在标题栏之前：它必须是第一个制表位，而且不能落在拖动区里。 */}
      <button
        type="button"
        onClick={() => contentRef.current?.focus()}
        className="sr-only cursor-pointer focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-lg focus:border focus:border-line focus:bg-surface focus:px-3 focus:py-2 focus:text-sm focus:text-ink"
      >
        {t("common.skipToContent")}
      </button>
      {chrome.customTitleBar && <TitleBar chrome={chrome} />}
      <div className="flex min-h-0 flex-1">
        <Sidebar
          page={page}
          compact={compact}
          collapsible={collapsible}
          onToggle={onToggleSidebar}
        />
        <main
          ref={contentRef}
          tabIndex={-1}
          className="min-w-0 flex-1 overflow-y-auto outline-none"
        >
          {/* 换页面时以页面为键重建，顺带重新播一遍淡入。 */}
          <div
            key={page}
            className="animate-fade-in mx-auto flex w-full max-w-[1080px] flex-col gap-4 px-6 py-5"
          >
            {children}
          </div>
        </main>
      </div>
    </div>
  );
}
