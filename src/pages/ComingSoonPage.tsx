import { useTranslation } from "react-i18next";

import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { pageDefinition, type PageId } from "../navigation";

/** 还没交付的模块页：说明它在哪一期交付。 */
export function ComingSoonPage({ page }: { page: PageId }) {
  const { t } = useTranslation();
  const definition = pageDefinition(page);
  const milestone = definition.milestone ?? "";

  return (
    <>
      <PageHeader title={t(`nav.${page}`)} description={t("common.comingSoon")} />
      <Card className="p-5 text-sm text-ink-muted">
        {t("common.comingSoonDetail", { milestone })}
      </Card>
    </>
  );
}
