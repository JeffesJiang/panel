import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { PageHeader } from "../components/PageHeader";
import { RefreshButton } from "../components/RefreshButton";
import { Card, Skeleton } from "../components/ui/Card";
import { ErrorState } from "../components/ui/Feedback";
import { FieldView, MetaText } from "../components/ui/FieldView";
import { useLocale } from "../hooks/useLocale";
import { useModule } from "../hooks/useModule";
import { toErrorMessage } from "../lib/hal/bridge";
import { formatTime } from "../lib/format";
import {
  fieldEntries,
  isFieldBag,
  isFieldBagList,
  toFieldId,
  type FieldBag,
  type ModuleId,
} from "../lib/hal/types";

/**
 * 一个模块的详情页：把 DTO 里的字段逐行列出来。
 *
 * 各模块共用这一个组件——每行怎么显示只取决于字段信封（§8.2.1），
 * 模块之间只有标题和字段文案不同。列表型模块（多块显卡）每块一组。
 */
export function ModulePage<M extends ModuleId>({ module }: { module: M }) {
  const { t } = useTranslation();
  const locale = useLocale();
  const { query, refresh } = useModule(module);
  const snapshot = query.data;

  // 文案键按模块名拼出来。i18next 的类型检查认不出带泛型的模板字符串，所以先标成 `string`；
  // 缺键由 `lib/hal/contract.test.ts` 的文案覆盖测试兜底。
  const titleKey: string = `page.${module}.title`;
  const descriptionKey: string = `page.${module}.description`;
  const moduleNameKey: string = `nav.${module}`;

  return (
    <>
      <PageHeader
        title={t(titleKey)}
        description={t(descriptionKey)}
        actions={
          <>
            {snapshot && (
              <MetaText>
                {t("common.scannedAt", { time: formatTime(snapshot.scannedAt, locale) })}
              </MetaText>
            )}
            <RefreshButton onClick={refresh} pending={query.isFetching} />
          </>
        }
      />

      {/* 刷新失败但手里还有上一次的数据：数据照常显示，只在上面提一句。 */}
      {query.error && snapshot && (
        <div
          role="status"
          className="rounded-lg border border-warn bg-warn-soft px-3 py-2 text-sm text-warn"
        >
          <span className="min-w-0 break-words">{toErrorMessage(query.error)}</span>
        </div>
      )}

      <Card>
        {query.error && !snapshot ? (
          <ErrorState message={toErrorMessage(query.error)} onRetry={() => void query.refetch()} />
        ) : snapshot ? (
          <ModuleBody
            data={snapshot.data}
            moduleName={t(moduleNameKey)}
            renderField={(key, field) => {
              const labelKey: string = `fields.${module}.${toFieldId(key)}`;
              return (
                <FieldRow
                  key={key}
                  label={t(labelKey)}
                  field={field}
                  onRetry={refresh}
                  retrying={query.isFetching}
                />
              );
            }}
          />
        ) : (
          <Skeleton rows={4} label={t("common.loading")} />
        )}
      </Card>
    </>
  );
}

/** 模块数据：一个对象，或者同类硬件的列表。多于一组时逐组显示，每组带一个小标题。 */
function ModuleBody({ data, moduleName, renderField }: {
  data: unknown;
  moduleName: string;
  renderField: (key: string, field: FieldBag[string]) => ReactNode;
}) {
  const { t } = useTranslation();
  const bags: FieldBag[] = isFieldBagList(data) ? data : isFieldBag(data) ? [data] : [];

  if (bags.length === 0) {
    // 既不是对象也不是列表：这是数据契约被破坏，不是重试能解决的问题。
    return (
      <div role="alert" className="p-5 text-sm text-ink-muted">
        {t("common.moduleUnavailable")}
      </div>
    );
  }

  return (
    <div className="flex flex-col">
      {bags.map((bag, index) => {
        const heading = t("common.itemOf", { name: moduleName, index: index + 1 });
        return (
          <section key={index} aria-label={bags.length > 1 ? heading : undefined}>
            {bags.length > 1 && (
              <h2 className="border-b border-line bg-surface-2 px-4 py-2 text-xs font-medium text-ink-muted">
                {heading}
              </h2>
            )}
            <dl className="divide-y divide-line">
              {fieldEntries(bag).map(([key, field]) => renderField(key, field))}
            </dl>
          </section>
        );
      })}
    </div>
  );
}

function FieldRow({ label, field, onRetry, retrying }: {
  label: string;
  field: FieldBag[string];
  onRetry: () => void;
  retrying: boolean;
}) {
  return (
    <div className="grid grid-cols-[minmax(112px,176px)_minmax(0,1fr)] gap-x-4 px-4 py-2.5">
      <dt className="pt-0.5 text-sm text-ink-muted">{label}</dt>
      <dd className="min-w-0 text-sm">
        <FieldView field={field} onRetry={onRetry} retrying={retrying} />
      </dd>
    </div>
  );
}
