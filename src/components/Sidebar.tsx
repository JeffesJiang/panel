import { PanelLeftClose, PanelLeftOpen } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { cx } from "../lib/cx";
import { PAGES, pageDefinition, type PageDefinition, type PageId } from "../navigation";

const TOP_PAGES = PAGES.filter((item) => item.group === "root" && item.id !== "settings");
const HARDWARE_PAGES = PAGES.filter((item) => item.group === "hardware");
const SYSTEM_PAGES = PAGES.filter((item) => item.group === "system");
const SETTINGS_PAGE = pageDefinition("settings");

interface SidebarProps {
  page: PageId;
  /** 只显示图标。 */
  compact: boolean;
  /** 允许用户手动收起 / 展开。窗口太窄而强制紧凑时为 `false`。 */
  collapsible: boolean;
  onToggle: () => void;
}

/** 左侧导航：图标 + 文字，可折叠成只有图标（NFR-6）。 */
export function Sidebar({ page, compact, collapsible, onToggle }: SidebarProps) {
  const { t } = useTranslation();
  const toggleLabel = compact ? t("nav.expand") : t("nav.collapse");

  return (
    <nav
      aria-label={t("nav.label")}
      className={cx(
        "flex shrink-0 flex-col border-r border-line bg-surface transition-[width] duration-150",
        compact ? "w-14" : "w-[216px]",
      )}
    >
      <div className="flex flex-1 flex-col gap-1 overflow-y-auto p-2">
        <NavList items={TOP_PAGES} page={page} compact={compact} />
        <NavSection label={t("nav.groupHardware")} compact={compact}>
          <NavList items={HARDWARE_PAGES} page={page} compact={compact} />
        </NavSection>
        <NavSection label={t("nav.groupSystem")} compact={compact}>
          <NavList items={SYSTEM_PAGES} page={page} compact={compact} />
        </NavSection>
      </div>
      <div className="flex flex-col gap-1 border-t border-line p-2">
        <NavList items={[SETTINGS_PAGE]} page={page} compact={compact} />
        {collapsible && (
          <button
            type="button"
            onClick={onToggle}
            aria-label={toggleLabel}
            title={toggleLabel}
            className={cx(
              "flex h-9 cursor-pointer items-center gap-2.5 rounded-lg px-2.5 text-sm text-ink-muted transition-colors",
              "hover:bg-surface-2 hover:text-ink",
            )}
          >
            {compact ? (
              <PanelLeftOpen className="size-4 shrink-0" aria-hidden="true" />
            ) : (
              <PanelLeftClose className="size-4 shrink-0" aria-hidden="true" />
            )}
            {!compact && <span>{toggleLabel}</span>}
          </button>
        )}
      </div>
    </nav>
  );
}

function NavSection({ label, compact, children }: {
  label: string;
  compact: boolean;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-1">
      {/* 收起时组名看不见，用读屏专用文本保留分组结构。 */}
      <div className={cx("px-2.5 pt-2 pb-1 text-xs text-ink-subtle", compact && "sr-only")}>
        {label}
      </div>
      {children}
    </div>
  );
}

function NavList({ items, page, compact }: {
  items: readonly PageDefinition[];
  page: PageId;
  compact: boolean;
}) {
  return (
    <ul className="flex flex-col gap-0.5">
      {items.map((item) => (
        <li key={item.id}>
          <NavItem item={item} active={item.id === page} compact={compact} />
        </li>
      ))}
    </ul>
  );
}

function NavItem({ item, active, compact }: {
  item: PageDefinition;
  active: boolean;
  compact: boolean;
}) {
  const { t } = useTranslation();
  const label = t(`nav.${item.id}`);
  const pending = item.milestone !== null;

  return (
    <a
      href={`#/${item.id}`}
      aria-current={active ? "page" : undefined}
      aria-label={compact ? label : undefined}
      title={compact ? label : undefined}
      className={cx(
        "flex h-9 items-center gap-2.5 rounded-lg px-2.5 text-sm transition-colors",
        active
          ? "bg-accent-soft font-medium text-accent"
          : "text-ink-muted hover:bg-surface-2 hover:text-ink",
        pending && !active && "text-ink-subtle",
      )}
    >
      <item.icon className={cx("size-4 shrink-0", pending && "opacity-50")} aria-hidden="true" />
      {!compact && (
        <>
          <span className="min-w-0 flex-1 truncate">{label}</span>
          {item.milestone && (
            <span className="text-xs text-ink-subtle tabular-nums">{item.milestone}</span>
          )}
        </>
      )}
    </a>
  );
}
