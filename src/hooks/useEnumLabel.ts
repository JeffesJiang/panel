import { useTranslation } from "react-i18next";

import { enumLabelKey } from "../lib/hal/types";

/**
 * 把一个字段的枚举取值翻成界面语言（例如通道模式 `dual` → 「双通道」）。
 *
 * 不是枚举字段，或者文案还没跟上这个取值时返回 `null`：调用方退回显示原始取值，
 * 而不是把文案键原样显示出来。
 */
export function useEnumLabel(fieldId: string | undefined, value: unknown): string | null {
  const { t, i18n } = useTranslation();
  const key = enumLabelKey(fieldId, value);
  return key !== null && i18n.exists(key) ? t(key) : null;
}
