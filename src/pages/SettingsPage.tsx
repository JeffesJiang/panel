import { Info, Languages, Monitor, Moon, Palette, Sun } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Segmented, type SegmentedOption } from "../components/ui/Segmented";
import { useAppVersion } from "../hooks/useAppVersion";
import { useProviderName } from "../hooks/useModule";
import { useSettings, type LanguageSetting, type Theme } from "../stores/settings";

type Translate = ReturnType<typeof useTranslation>["t"];

interface SettingItem<T extends string> {
  readonly value: T;
  /** 文案键。 */
  readonly labelKey: string;
  readonly icon?: LucideIcon;
}

const THEMES: readonly SettingItem<Theme>[] = [
  { value: "system", labelKey: "settings.theme.system", icon: Monitor },
  { value: "light", labelKey: "settings.theme.light", icon: Sun },
  { value: "dark", labelKey: "settings.theme.dark", icon: Moon },
];

const LANGUAGES: readonly SettingItem<LanguageSetting>[] = [
  { value: "system", labelKey: "settings.language.system", icon: Languages },
  { value: "zh-CN", labelKey: "settings.language.zh-CN" },
  { value: "en", labelKey: "settings.language.en" },
];

/**
 * 设置页。M1 只有主题和语言两项（FR-13-1、FR-13-2），其余设置项随对应功能在 M4 交付。
 */
export function SettingsPage() {
  const { t } = useTranslation();
  const theme = useSettings((state) => state.theme);
  const setTheme = useSettings((state) => state.setTheme);
  const language = useSettings((state) => state.language);
  const setLanguage = useSettings((state) => state.setLanguage);
  const version = useAppVersion();
  const providerName = useProviderName();

  return (
    <>
      <PageHeader title={t("page.settings.title")} description={t("page.settings.description")} />

      <div className="flex max-w-[720px] flex-col gap-4">
        <SettingSection icon={Palette} title={t("settings.appearance")}>
          <SettingRow label={t("settings.theme.label")}>
            <Segmented
              label={t("settings.theme.label")}
              value={theme}
              options={toOptions(THEMES, t)}
              onChange={setTheme}
            />
          </SettingRow>
          <SettingRow label={t("settings.language.label")}>
            <Segmented
              label={t("settings.language.label")}
              value={language}
              options={toOptions(LANGUAGES, t)}
              onChange={setLanguage}
            />
          </SettingRow>
        </SettingSection>

        <SettingSection icon={Info} title={t("settings.about")}>
          <SettingRow label={t("settings.version")}>
            <span className="text-sm tabular-nums">{version ?? t("settings.devBuild")}</span>
          </SettingRow>
          <SettingRow label={t("settings.provider")}>
            <span className="text-sm">{providerLabel(providerName, t) ?? "…"}</span>
          </SettingRow>
        </SettingSection>
      </div>
    </>
  );
}

function toOptions<T extends string>(
  items: readonly SettingItem<T>[],
  t: Translate,
): readonly SegmentedOption<T>[] {
  return items.map((item) => ({ value: item.value, label: t(item.labelKey), icon: item.icon }));
}

/** 数据来源的名字翻成文案；以后接入新来源但还没写文案时，直接显示它的名字。 */
function providerLabel(providerName: string | null, t: Translate): string | null {
  if (providerName === null) {
    return null;
  }
  return t(`settings.providerValues.${providerName}`, { defaultValue: providerName });
}

function SettingSection({ icon: Icon, title, children }: {
  icon: LucideIcon;
  title: string;
  children: ReactNode;
}) {
  return (
    <Card>
      <h2 className="flex items-center gap-2 border-b border-line px-4 py-3 text-sm font-medium">
        <Icon className="size-4 text-ink-subtle" aria-hidden="true" />
        {title}
      </h2>
      <div className="divide-y divide-line">{children}</div>
    </Card>
  );
}

function SettingRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2 px-4 py-3">
      <span className="text-sm">{label}</span>
      {children}
    </div>
  );
}
