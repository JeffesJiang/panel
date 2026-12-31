import { useId, type ReactNode } from "react";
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
  nestedDto,
  toFieldId,
  type FieldBag,
  type ModuleId,
} from "../lib/hal/types";

/** 字段的文案键：`fields.<DTO 名>.<字段名>`。 */
function fieldLabelKey(dto: string, key: string): string {
  return `fields.${dto}.${toFieldId(key)}`;
}

/** 字段在契约里的 id：`<DTO 名>.<字段名>`。 */
function fieldIdOf(dto: string, key: string): string {
  return `${dto}.${toFieldId(key)}`;
}

/** 一行该显示的字段：模块自己的字段，或者列表项里的字段，用的是同一种行。 */
type Entry = readonly [key: string, field: FieldBag[string]];
type RenderRow = (dto: string, key: string, field: FieldBag[string]) => ReactNode;

/** 值是「每一项又是一组字段」的列表的字段，连同拆好的列表。 */
interface NestedList {
  items: FieldBag[];
  /** 列表项的 DTO 名，例如 `memory_slot`。 */
  itemDto: string;
}

/** 值是列表的那个字段本身，连同拆好的列表。 */
interface NestedEntry extends NestedList {
  key: string;
  /** 列表所属的字段，也就是标签取自哪个字段（例如「插槽」）。 */
  labelKey: string;
}

/** 这个字段的值是不是上面说的那种列表；是的话把列表拆出来。 */
function nestedList(fieldId: string, field: FieldBag[string]): NestedList | null {
  const itemDto = nestedDto(fieldId, field);
  // 形状刚由 `nestedDto` 核对过。
  return itemDto === null ? null : { items: field.value as FieldBag[], itemDto };
}

/** 把一组字段分成「逐行显示的」和「值为列表的」两类，后者排在后面。 */
function splitFields(bag: FieldBag, dto: string): { rows: Entry[]; lists: NestedEntry[] } {
  const rows: Entry[] = [];
  const lists: NestedEntry[] = [];
  for (const [key, field] of fieldEntries(bag)) {
    const list = nestedList(fieldIdOf(dto, key), field);
    if (list === null) {
      rows.push([key, field]);
    } else {
      lists.push({ key, labelKey: fieldLabelKey(dto, key), ...list });
    }
  }
  return { rows, lists };
}

/**
 * 一个模块的详情页：把 DTO 里的字段逐行列出。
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
            dto={module}
            moduleName={t(moduleNameKey)}
            onRetry={refresh}
            retrying={query.isFetching}
            renderRow={(dto, key, field) => (
              <FieldRow
                key={key}
                label={t(fieldLabelKey(dto, key))}
                fieldId={fieldIdOf(dto, key)}
                field={field}
                onRetry={refresh}
                retrying={query.isFetching}
              />
            )}
          />
        ) : (
          <Skeleton rows={4} label={t("common.loading")} />
        )}
      </Card>
    </>
  );
}

/**
 * 模块数据：一个对象，或者同类硬件的列表。多于一组时逐组显示，每组带一个小标题。
 *
 * 一组里的普通字段逐行显示；值为列表的字段（例如内存插槽）排在后面各成一块，免得把普通字段隔开。
 */
function ModuleBody({ data, dto, moduleName, renderRow, onRetry, retrying }: {
  data: unknown;
  /** 这组字段的 DTO 名，用来拼文案键：模块自己（`memory`），或者列表型模块里一项的 DTO（`gpu`）。 */
  dto: string;
  moduleName: string;
  renderRow: RenderRow;
  onRetry: () => void;
  retrying: boolean;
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
        const { rows, lists } = splitFields(bag, dto);
        return (
          <section key={index} aria-label={bags.length > 1 ? heading : undefined}>
            {bags.length > 1 && (
              <h2 className="border-b border-line bg-surface-2 px-4 py-2 text-xs font-medium text-ink-muted">
                {heading}
              </h2>
            )}
            {rows.length > 0 && (
              <dl className="divide-y divide-line">
                {rows.map(([key, field]) => renderRow(dto, key, field))}
              </dl>
            )}
            {lists.map(({ key, labelKey, items, itemDto }) => (
              <NestedList
                key={key}
                label={t(labelKey)}
                // 每一项的名称和列表字段的名称分开（英文名词有单复数）；没给的话退回用字段名称。
                itemName={t(`common.items.${itemDto}`, { defaultValue: t(labelKey) })}
                items={items}
                itemDto={itemDto}
                renderRow={renderRow}
                onRetry={onRetry}
                retrying={retrying}
              />
            ))}
          </section>
        );
      })}
    </div>
  );
}

/** 列表项不超过这么多字段时排成表格。 */
const TABLE_MAX_COLUMNS = 4;

/**
 * 值是一个列表的字段（插槽、内存条），每一项又是一组字段。
 *
 * 字段不多时排成表格，一眼看全（插槽）；字段多的按组分条列出（内存条），免得表格横向超出窗口。
 * `label` 是这个字段自己的名称（「内存条」），`itemName` 是其中每一项的名称（英文里两者有单复数之别）。
 */
function NestedList({ label, itemName, items, itemDto, renderRow, onRetry, retrying }: {
  label: string;
  itemName: string;
  items: FieldBag[];
  itemDto: string;
  renderRow: RenderRow;
  onRetry: () => void;
  retrying: boolean;
}) {
  const { t } = useTranslation();
  const titleId = useId();
  const columns = Object.keys(items[0] ?? {});
  const tabular = columns.length > 0 && columns.length <= TABLE_MAX_COLUMNS;

  return (
    <div className="border-t border-line">
      <h2 id={titleId} className="px-4 py-2 text-xs font-medium text-ink-muted">
        {label}
      </h2>
      {items.length === 0 ? (
        <p className="px-4 pb-3 text-sm text-ink-subtle">{t("common.emptyList")}</p>
      ) : tabular ? (
        <table aria-labelledby={titleId} className="w-full border-collapse text-sm">
          <thead>
            <tr className="border-b border-line">
              {columns.map((key) => (
                <th
                  key={key}
                  scope="col"
                  className="px-4 py-2 text-left text-xs font-normal text-ink-subtle"
                >
                  {t(fieldLabelKey(itemDto, key))}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {items.map((item, index) => (
              <tr key={index} className="border-b border-line last:border-b-0">
                {columns.map((key) => {
                  const field = item[key];
                  return (
                    <td key={key} className="px-4 py-2 align-top">
                      {field !== undefined && (
                        <FieldView
                          field={field}
                          fieldId={fieldIdOf(itemDto, key)}
                          onRetry={onRetry}
                          retrying={retrying}
                        />
                      )}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <ol aria-labelledby={titleId} className="flex flex-col">
          {items.map((item, index) => (
            <li key={index}>
              {items.length > 1 && (
                <h3 className="border-t border-line bg-surface-2 px-4 py-2 text-xs font-medium text-ink-muted">
                  {t("common.itemOf", { name: itemName, index: index + 1 })}
                </h3>
              )}
              <dl className="divide-y divide-line">
                {fieldEntries(item).map(([key, field]) => renderRow(itemDto, key, field))}
              </dl>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}

function FieldRow({ label, fieldId, field, onRetry, retrying }: {
  label: string;
  fieldId: string;
  field: FieldBag[string];
  onRetry: () => void;
  retrying: boolean;
}) {
  return (
    <div className="grid grid-cols-[minmax(112px,176px)_minmax(0,1fr)] gap-x-4 px-4 py-2.5">
      <dt className="pt-0.5 text-sm text-ink-muted">{label}</dt>
      <dd className="min-w-0 text-sm">
        <FieldView field={field} fieldId={fieldId} onRetry={onRetry} retrying={retrying} />
      </dd>
    </div>
  );
}
