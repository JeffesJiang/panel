import { useEffect, useRef } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { AppShell } from "./components/AppShell";
import { useHashRoute } from "./hooks/useHashRoute";
import { useMediaQuery } from "./hooks/useMediaQuery";
import { useTheme } from "./hooks/useTheme";
import { useWindowChrome } from "./hooks/useWindowChrome";
import { NARROW_LAYOUT_QUERY } from "./layout";
import type { PageId } from "./navigation";
import { ComingSoonPage } from "./pages/ComingSoonPage";
import { ModulePage } from "./pages/ModulePage";
import { SettingsPage } from "./pages/SettingsPage";
import { SummaryPage } from "./pages/SummaryPage";
import { resolveLanguage, useSettings } from "./stores/settings";

export default function App() {
  const { i18n } = useTranslation();
  const page = useHashRoute();
  const theme = useSettings((state) => state.theme);
  const languageSetting = useSettings((state) => state.language);
  const sidebarCollapsed = useSettings((state) => state.sidebarCollapsed);
  const toggleSidebar = useSettings((state) => state.toggleSidebar);
  const narrow = useMediaQuery(NARROW_LAYOUT_QUERY);
  const chrome = useWindowChrome();
  const contentRef = useRef<HTMLElement>(null);

  useTheme(theme);

  // FR-13-2：切换语言即时生效，不用重启。
  useEffect(() => {
    const language = resolveLanguage(languageSetting);
    void i18n.changeLanguage(language);
    document.documentElement.lang = language;
  }, [i18n, languageSetting]);

  return (
    <AppShell
      page={page}
      chrome={chrome}
      compact={narrow || sidebarCollapsed}
      collapsible={!narrow}
      onToggleSidebar={toggleSidebar}
      contentRef={contentRef}
    >
      {renderPage(page)}
    </AppShell>
  );
}

function renderPage(page: PageId): ReactNode {
  switch (page) {
    case "summary":
      return <SummaryPage />;
    case "cpu":
    case "memory":
    case "gpu":
    case "motherboard":
    case "os":
      return <ModulePage module={page} />;
    case "settings":
      return <SettingsPage />;
    default:
      return <ComingSoonPage page={page} />;
  }
}
