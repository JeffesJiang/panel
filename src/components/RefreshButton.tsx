import { RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";

import { cx } from "../lib/cx";
import { Button } from "./ui/Feedback";

interface RefreshButtonProps {
  onClick: () => void;
  /** 正在读取。 */
  pending: boolean;
}

export function RefreshButton({ onClick, pending }: RefreshButtonProps) {
  const { t } = useTranslation();
  return (
    <Button onClick={onClick} disabled={pending} aria-label={t("common.refresh")}>
      <RefreshCw className={cx("size-4", pending && "animate-spin")} aria-hidden="true" />
      {pending ? t("common.refreshing") : t("common.refresh")}
    </Button>
  );
}
