import { useTranslation } from "react-i18next";

import type { Language } from "../stores/settings";

/** 当前界面语言对应的区域设置。数字和时间都按它来格式化。 */
export function useLocale(): Language {
  const { i18n } = useTranslation();
  const language = i18n.resolvedLanguage ?? i18n.language;
  return language.toLowerCase().startsWith("zh") ? "zh-CN" : "en";
}
