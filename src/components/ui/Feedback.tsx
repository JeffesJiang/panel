import { TriangleAlert } from "lucide-react";
import type { ComponentProps } from "react";
import { useTranslation } from "react-i18next";

import { cx } from "../../lib/cx";

export function Button({ className, ...rest }: ComponentProps<"button">) {
  return (
    <button
      type="button"
      className={cx(
        "inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg border border-line bg-surface px-3 text-sm text-ink-muted transition-colors",
        "hover:bg-surface-2 hover:text-ink active:bg-surface-2",
        "disabled:cursor-default disabled:opacity-60",
        className,
      )}
      {...rest}
    />
  );
}

/** 整个模块都读不到时的提示（NFR-16：失败要有原因，并且能重试）。 */
export function ErrorState({ message, onRetry, className }: {
  message: string;
  onRetry: () => void;
  className?: string;
}) {
  const { t } = useTranslation();
  return (
    <div
      role="alert"
      className={cx("flex flex-col items-start gap-3 p-5", className)}
    >
      <div className="flex items-center gap-2 text-sm text-warn">
        <TriangleAlert className="size-4" aria-hidden="true" />
        <span>{message}</span>
      </div>
      <Button onClick={onRetry}>{t("common.retry")}</Button>
    </div>
  );
}
