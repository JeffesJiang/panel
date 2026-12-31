import type { UseQueryResult } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Fragment, type ReactNode } from "react";

import { PageHeader } from "../components/PageHeader";
import { RefreshButton } from "../components/RefreshButton";
import { Badge } from "../components/ui/Badge";
import { Card, Skeleton } from "../components/ui/Card";
import { ErrorState } from "../components/ui/Feedback";
import { FieldView, MetaText } from "../components/ui/FieldView";
import { useEnumLabel } from "../hooks/useEnumLabel";
import { useLocale } from "../hooks/useLocale";
import { useModule, useProviderName, useRefreshAll } from "../hooks/useModule";
import { toErrorMessage } from "../lib/hal/bridge";
import { formatBytes, formatNumber, formatTime } from "../lib/format";
import type {
  CpuInfo,
  FieldValue,
  GpuAdapter,
  MemoryInfo,
  ModuleId,
  ModuleSnapshot,
  MotherboardInfo,
  OsInfo,
} from "../lib/hal/types";
import type { Language } from "../stores/settings";

/**
 * 摘要页：这台电脑的概况。
 *
 * 目前放已经打通的五个模块，用来验证「读取 → 展示」整条链路；
 * FR-01 要求的完整卡片、性能速览条和状态图标在后续里程碑交付。
 */
export function SummaryPage() {
  const { t } = useTranslation();
  const locale = useLocale();
  const os = useModule("os");
  const board = useModule("motherboard");
  const cpu = useModule("cpu");
  const memory = useModule("memory");
  const gpu = useModule("gpu");
  const refreshAll = useRefreshAll();
  const providerName = useProviderName();

  const queries = [os.query, board.query, cpu.query, memory.query, gpu.query];
  const pending = queries.some((query) => query.isFetching);
  const scannedAt = latestScannedAt(queries);

  return (
    <>
      <PageHeader
        title={t("page.summary.title")}
        description={t("page.summary.description")}
        actions={
          <>
            {providerName !== null && providerName !== "windows" && (
              <Badge
                tone="warn"
                title={t(`settings.providerValues.${providerName}`, {
                  defaultValue: providerName,
                })}
              >
                {t("common.demoData")}
              </Badge>
            )}
            {scannedAt !== null && (
              <MetaText>{t("common.scannedAt", { time: formatTime(scannedAt, locale) })}</MetaText>
            )}
            <RefreshButton onClick={refreshAll} pending={pending} />
          </>
        }
      />

      <Card>
        <Loaded query={os.query}>
          {(snapshot) => (
            <dl className="grid grid-cols-1 gap-x-6 gap-y-4 p-4 sm:grid-cols-3">
              <Stat label={t("fields.os.device_name")}>
                <FieldView
                  field={snapshot.data.deviceName}
                  onRetry={os.refresh}
                  retrying={os.query.isFetching}
                />
              </Stat>
              <Stat label={t("page.os.title")}>
                <OsLabel
                  info={snapshot.data}
                  onRetry={os.refresh}
                  retrying={os.query.isFetching}
                />
              </Stat>
              <Stat label={t("fields.os.user_name")}>
                <FieldView
                  field={snapshot.data.userName}
                  onRetry={os.refresh}
                  retrying={os.query.isFetching}
                />
              </Stat>
            </dl>
          )}
        </Loaded>
      </Card>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader title={t("nav.motherboard")} detailsHref="#/motherboard" />
          <Loaded query={board.query}>
            {(snapshot) => <MotherboardSummary info={snapshot.data} />}
          </Loaded>
        </Card>
        <Card>
          <CardHeader title={t("nav.cpu")} detailsHref="#/cpu" />
          <Loaded query={cpu.query}>
            {(snapshot) => (
              <CpuSummary info={snapshot.data} onRetry={cpu.refresh} retrying={cpu.query.isFetching} />
            )}
          </Loaded>
        </Card>
        <Card>
          <CardHeader title={t("nav.memory")} detailsHref="#/memory" />
          <Loaded query={memory.query}>{(snapshot) => <MemorySummary info={snapshot.data} />}</Loaded>
        </Card>
        <Card>
          <CardHeader title={t("nav.gpu")} detailsHref="#/gpu" />
          <Loaded query={gpu.query}>{(snapshot) => <GpuSummary adapters={snapshot.data} />}</Loaded>
        </Card>
      </div>
    </>
  );
}

/**
 * 按模块查询的状态显示：出错（且没有上一次的数据）→ 原因和重试；还在读 → 占位；
 * 有数据 → 交给子函数渲染。
 */
function Loaded<M extends ModuleId>({ query, children }: {
  query: UseQueryResult<ModuleSnapshot<M>, Error>;
  children: (snapshot: ModuleSnapshot<M>) => ReactNode;
}) {
  const { t } = useTranslation();
  if (query.error && !query.data) {
    return <ErrorState message={toErrorMessage(query.error)} onRetry={() => void query.refetch()} />;
  }
  if (!query.data) {
    return <Skeleton rows={3} label={t("common.loading")} />;
  }
  return children(query.data);
}

/** 几个模块里最近一次的采集时间；一个都还没读到时是 `null`。 */
function latestScannedAt(queries: ReadonlyArray<UseQueryResult<ModuleSnapshot, Error>>): number | null {
  const times = queries.flatMap((query) => (query.data ? [query.data.scannedAt] : []));
  return times.length > 0 ? Math.max(...times) : null;
}

function Stat({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="min-w-0">
      <dt className="text-xs text-ink-subtle">{label}</dt>
      <dd className="mt-1 min-w-0 text-sm font-medium break-words">{children}</dd>
    </div>
  );
}

function CardHeader({ title, detailsHref }: { title: string; detailsHref?: string }) {
  const { t } = useTranslation();
  return (
    <div className="flex items-center justify-between gap-3 border-b border-line px-4 py-3">
      <h2 className="text-sm font-medium">{title}</h2>
      {detailsHref && (
        <a
          href={detailsHref}
          className="text-xs font-normal text-accent hover:underline focus-visible:rounded focus-visible:outline-offset-2"
        >
          {t("common.viewDetails")}
        </a>
      )}
    </div>
  );
}

/** 「Windows 11 Pro · 24H2 · 26100.4061」。哪一段没读到就省略哪一段。 */
function OsLabel({ info, onRetry, retrying }: {
  info: OsInfo;
  onRetry: () => void;
  retrying: boolean;
}) {
  const segments: ReadonlyArray<readonly [string, FieldValue<string>]> = [
    ["name", info.name],
    ["version", info.displayVersion],
    ["build", info.build],
  ];
  // 连产品名都没读到：按它的原因显示降级态。
  if (info.name.value === null) {
    return <FieldView field={info.name} onRetry={onRetry} retrying={retrying} />;
  }
  const present = segments.filter(([, field]) => field.value !== null);
  return (
    <span className="inline-flex max-w-full flex-wrap items-baseline gap-x-1.5">
      {present.map(([id, field]) => (
        <span
          key={id}
          className={id === "name" ? undefined : "font-normal text-ink-muted tabular-nums"}
        >
          {id !== "name" && "· "}
          {field.value}
        </span>
      ))}
    </span>
  );
}

function CpuSummary({ info, onRetry, retrying }: {
  info: CpuInfo;
  onRetry: () => void;
  retrying: boolean;
}) {
  const { t } = useTranslation();
  const locale = useLocale();
  const physical = info.physicalCores.value;
  const logical = info.logicalProcessors.value;

  return (
    <div className="flex flex-col gap-2 p-4">
      <FieldView field={info.model} />
      {physical === null && logical === null ? (
        <FieldView field={info.physicalCores} onRetry={onRetry} retrying={retrying} />
      ) : (
        <span className="text-sm text-ink-muted tabular-nums">
          {t("summary.cores", {
            physical: count(info.physicalCores, locale),
            logical: count(info.logicalProcessors, locale),
          })}
        </span>
      )}
    </div>
  );
}

function count(field: FieldValue<number>, locale: Language): string {
  return field.value === null ? "—" : formatNumber(field.value, locale);
}

/**
 * 主板一行是型号；下面一行依次是厂商、BIOS 版本、发布日期、固件类型，哪一段没读到就省略哪一段。
 * 序列号是敏感信息，摘要里不展示。
 */
function MotherboardSummary({ info }: { info: MotherboardInfo }) {
  const { t } = useTranslation();
  const firmwareLabel = useEnumLabel("motherboard.firmware_type", info.firmwareType.value);
  const details: string[] = [];
  if (info.manufacturer.value !== null) {
    details.push(info.manufacturer.value);
  }
  if (info.biosVersion.value !== null) {
    details.push(t("summary.biosVersion", { version: info.biosVersion.value }));
  }
  if (info.biosDate.value !== null) {
    details.push(info.biosDate.value);
  }
  // 固件类型的文案还没跟上时（前后端版本不一致），退回显示原始取值。
  if (info.firmwareType.value !== null) {
    details.push(firmwareLabel ?? info.firmwareType.value);
  }

  return (
    <div className="flex flex-col gap-2 p-4">
      <FieldView field={info.model} />
      {details.length > 0 && <MetaText>{details.join(" · ")}</MetaText>}
    </div>
  );
}

/** 每块显卡一行：型号，后面跟独立显存容量。 */
function GpuSummary({ adapters }: { adapters: GpuAdapter[] }) {
  const { t } = useTranslation();
  return (
    <ul className="flex flex-col gap-3 p-4">
      {adapters.map((adapter, index) => (
        <li key={index} className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <FieldView field={adapter.model} />
          {adapter.dedicatedMemory.value !== null && (
            <MetaText>
              {t("fields.gpu.dedicated_memory")} {formatBytes(adapter.dedicatedMemory.value)}
            </MetaText>
          )}
        </li>
      ))}
    </ul>
  );
}

function MemorySummary({ info }: { info: MemoryInfo }) {
  const { t } = useTranslation();
  const total = info.totalPhysical.value;
  const available = info.availablePhysical.value;
  let usedPercent: number | null = null;
  if (total !== null && available !== null && total > 0 && available >= 0) {
    usedPercent = ((total - available) / total) * 100;
  }

  // 「DDR5 · 5600 MT/s · 双通道」：哪一段没读到就省略哪一段。
  const specs: ReadonlyArray<readonly [id: string, field: FieldValue<unknown>]> = [
    ["memory.memory_type", info.memoryType],
    ["memory.speed", info.speed],
    ["memory.channel_mode", info.channelMode],
  ];
  const shown = specs.filter(([, field]) => field.value !== null);

  return (
    <div className="flex flex-col gap-3 p-4">
      <FieldView field={info.totalPhysical} />
      {usedPercent !== null && available !== null && (
        <>
          <div
            role="progressbar"
            aria-label={t("summary.memoryUsed", { percent: Math.round(usedPercent) })}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(usedPercent)}
            className="h-1.5 overflow-hidden rounded-full bg-surface-2"
          >
            <div
              className="h-full rounded-full bg-accent transition-[width] duration-150"
              style={{ width: `${usedPercent}%` }}
            />
          </div>
          <MetaText>
            {t("summary.memoryUsed", { percent: Math.round(usedPercent) })}
            {" · "}
            {t("summary.memoryAvailable", { size: formatBytes(available) })}
          </MetaText>
        </>
      )}
      {shown.length > 0 && (
        <MetaText>
          {shown.map(([id, field], index) => (
            <Fragment key={id}>
              {index > 0 && " · "}
              <FieldView field={field} fieldId={id} />
            </Fragment>
          ))}
        </MetaText>
      )}
    </div>
  );
}
