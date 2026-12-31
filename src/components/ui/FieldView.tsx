import { Ban, CircleOff, EyeOff, Lock, RefreshCw, Search } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { useEnumLabel } from "../../hooks/useEnumLabel";
import { useLocale } from "../../hooks/useLocale";
import { cx } from "../../lib/cx";
import { formatField } from "../../lib/format";
import type { FieldError, FieldValue } from "../../lib/hal/types";
import { Badge } from "./Badge";
import { Button } from "./Feedback";

interface FieldViewProps {
  field: FieldValue<unknown>;
  /**
   * 字段在契约里的 id（例如 `memory.channel_mode`）。取值是枚举的字段靠它找到文案，
   * 不给的话枚举值按原始取值显示。
   */
  fieldId?: string;
  /** 重新读取这个字段所在的模块。只有「不可用」状态会用到（§8.2.1）。 */
  onRetry?: () => void;
  /** 正在重新读取。 */
  retrying?: boolean;
}

/**
 * 一个字段的展示：有值就显示值（连同可信度标注），没值就按原因显示降级态。
 * 各状态的规则见需求文档 §8.2.1 的「失败原因」表。
 */
export function FieldView({ field, fieldId, onRetry, retrying = false }: FieldViewProps) {
  if (field.value !== null) {
    return <PresentValue field={field} fieldId={fieldId} />;
  }
  return <MissingValue field={field} onRetry={onRetry} retrying={retrying} />;
}

function PresentValue({ field, fieldId }: FieldViewProps) {
  const { t } = useTranslation();
  const locale = useLocale();
  // 枚举值（例如通道模式 `dual`）显示成文案。
  const enumLabel = useEnumLabel(fieldId, field.value);
  // 布尔值（例如安全启动）显示成「是 / 否」；其余的值按单位格式化。
  const text =
    enumLabel ??
    (typeof field.value === "boolean"
      ? t(field.value ? "common.yes" : "common.no")
      : formatField(field, locale));
  return (
    <span className="inline-flex max-w-full flex-wrap items-center gap-x-2 gap-y-1 align-baseline">
      <span className="tabular-nums break-words">{text}</span>
      {field.confidence === "estimated" && <Badge tone="warn">{t("state.estimated")}</Badge>}
      {field.confidence === "unknown" && <Badge tone="neutral">{t("state.unrecognized")}</Badge>}
      {field.sensitive && (
        <EyeOff
          className="size-3.5 shrink-0 text-ink-subtle"
          role="img"
          aria-label={t("state.sensitive")}
        />
      )}
    </span>
  );
}

/**
 * 每种失败原因怎么表现。`Record<FieldError, …>` 让以后新增一种原因时这里必须跟着补。
 * `retry` 为真的只有「不可用」：读失败了值得再试一次；其余原因重试也没有用。
 */
const MISSING: Record<
  FieldError,
  { label: string; hint: string | null; icon: LucideIcon; retry: boolean }
> = {
  unavailable: {
    label: "state.unavailable",
    hint: "state.unavailableHint",
    icon: CircleOff,
    retry: true,
  },
  permissionDenied: {
    label: "state.permissionDenied",
    hint: "state.permissionDeniedHint",
    icon: Lock,
    retry: false,
  },
  notImplemented: {
    label: "state.notImplemented",
    hint: "state.notImplementedHint",
    icon: Ban,
    retry: false,
  },
  notSupported: {
    label: "state.notSupported",
    hint: "state.notSupportedHint",
    icon: CircleOff,
    retry: false,
  },
  unknown: {
    label: "state.unknown",
    hint: "state.unknownHint",
    icon: Search,
    retry: false,
  },
};

function MissingValue({ field, onRetry, retrying }: FieldViewProps) {
  const { t } = useTranslation();
  const missing = field.error ? MISSING[field.error] : undefined;
  if (!missing) {
    // 契约是「没值就必须带原因」。真出现没值也没原因的字段，只能显示占位符。
    return <span className="text-ink-subtle">—</span>;
  }
  const Icon = missing.icon;
  return (
    <span className="inline-flex max-w-full flex-wrap items-center gap-x-2 gap-y-1 align-baseline">
      <span className="inline-flex items-center gap-1.5 text-ink-muted">
        <Icon className="size-4 shrink-0" aria-hidden="true" />
        {t(missing.label)}
      </span>
      {missing.hint && <span className="text-xs text-ink-subtle">{t(missing.hint)}</span>}
      {missing.retry && onRetry && (
        <Button
          className="h-7 px-2 text-xs"
          onClick={onRetry}
          disabled={retrying}
          aria-busy={retrying}
        >
          {retrying && <RefreshCw className="size-3.5 animate-spin" aria-hidden="true" />}
          {t("common.retry")}
        </Button>
      )}
    </span>
  );
}

/** 采集时间这类次要信息。 */
export function MetaText({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <span className={cx("text-xs text-ink-subtle tabular-nums", className)}>{children}</span>
  );
}
