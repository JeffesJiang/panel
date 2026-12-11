import type { ComponentProps } from "react";

import { cx } from "../../lib/cx";

export function Card({ className, children, ...rest }: ComponentProps<"section">) {
  return (
    <section
      className={cx("rounded-card border border-line bg-surface shadow-card", className)}
      {...rest}
    >
      {children}
    </section>
  );
}

/**
 * 数据还没到时占位的一组灰条。
 *
 * `label` 是给读屏软件的说明（例如「正在读取…」）；不给的话整组对辅助技术隐藏。
 */
export function Skeleton({
  rows = 3,
  label,
  className,
}: {
  rows?: number;
  label?: string;
  className?: string;
}) {
  return (
    <div
      className={cx("flex flex-col gap-3 p-4", className)}
      role={label === undefined ? undefined : "status"}
      aria-busy="true"
      aria-label={label}
      aria-hidden={label === undefined ? "true" : undefined}
    >
      {Array.from({ length: rows }, (_, index) => (
        <div
          key={index}
          className="h-4 animate-pulse rounded bg-surface-2"
          style={{ width: `${92 - index * 14}%` }}
        />
      ))}
    </div>
  );
}
