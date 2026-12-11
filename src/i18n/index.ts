import i18next from "i18next";
import { initReactI18next } from "react-i18next";

import { resolveLanguage, useSettings } from "../stores/settings";
import { en } from "./en";
import { zhCN } from "./zh-CN";

void i18next.use(initReactI18next).init({
  resources: {
    "zh-CN": { translation: zhCN },
    en: { translation: en },
  },
  lng: resolveLanguage(useSettings.getState().language),
  fallbackLng: "zh-CN",
  // React 自己会转义，不需要 i18next 再转一次。
  interpolation: { escapeValue: false },
  react: { useSuspense: false },
});

export default i18next;
