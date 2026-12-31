import type { FieldValue, Unit } from "./hal/types";
import type { Language } from "../stores/settings";

const BYTE_UNITS = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"] as const;

/** 容量的展示进制。进制切换的设置项在 M4，这里先固定用二进制。 */
const BYTE_BASE = 1024;

/** 字节数转成易读的容量，例如 `33489879040` → `31.19 GiB`。 */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) {
    return "—";
  }
  let value = bytes;
  let unit = 0;
  while (value >= BYTE_BASE && unit < BYTE_UNITS.length - 1) {
    value /= BYTE_BASE;
    unit += 1;
  }
  const unitLabel = BYTE_UNITS[unit] ?? "";
  return unit === 0 ? `${value.toFixed(0)} ${unitLabel}` : `${value.toFixed(2)} ${unitLabel}`;
}

/** 频率转成易读的形式，例如 `3800000000` → `3.80 GHz`。 */
export function formatHertz(hertz: number): string {
  if (!Number.isFinite(hertz) || hertz < 0) {
    return "—";
  }
  if (hertz >= 1e9) {
    return `${(hertz / 1e9).toFixed(2)} GHz`;
  }
  if (hertz >= 1e6) {
    return `${(hertz / 1e6).toFixed(0)} MHz`;
  }
  return `${hertz.toFixed(0)} Hz`;
}

export function formatNumber(value: number, language: Language): string {
  return new Intl.NumberFormat(language, { maximumFractionDigits: 2 }).format(value);
}

/** 每秒传输次数转成 MT/s，例如 `5600000000` → `5600`。不加千位分隔，和「DDR5-5600」的写法一致。 */
function formatTransfers(value: number, language: Language): string {
  return new Intl.NumberFormat(language, { useGrouping: false, maximumFractionDigits: 2 }).format(
    value / 1e6,
  );
}

/** 按字段的单位把一个值格式化成展示文本。 */
export function formatValue(value: unknown, unit: Unit, language: Language): string {
  if (Array.isArray(value)) {
    return value.map((item) => formatValue(item, unit, language)).join(" / ");
  }
  if (typeof value === "number") {
    switch (unit) {
      case "byte":
        return formatBytes(value);
      case "hertz":
        return formatHertz(value);
      case "celsius":
        return `${formatNumber(value, language)} °C`;
      case "volt":
        return `${value.toFixed(3)} V`;
      case "millivolt":
        // 基单位是 mV，上到一伏之后换成 V 读起来更顺。
        return value >= 1000
          ? `${formatNumber(value / 1000, language)} V`
          : `${formatNumber(value, language)} mV`;
      case "transferPerSecond":
        return `${formatTransfers(value, language)} MT/s`;
      case "watt":
        return `${formatNumber(value, language)} W`;
      case "percent":
        return `${formatNumber(value, language)} %`;
      case "second":
        return `${formatNumber(value, language)} s`;
      case "milliwattHour":
        // 基单位是 mWh，数值大了换成 Wh 读起来更顺。
        return value >= 1000
          ? `${formatNumber(value / 1000, language)} Wh`
          : `${formatNumber(value, language)} mWh`;
      case "none":
        return formatNumber(value, language);
    }
  }
  return String(value);
}

export function formatField(field: FieldValue<unknown>, language: Language): string {
  return field.value === null ? "" : formatValue(field.value, field.unit, language);
}

/** 采集时间转成本地时间，例如 `22:31:07`。 */
export function formatTime(unixMilliseconds: number, language: Language): string {
  return new Intl.DateTimeFormat(language, {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).format(new Date(unixMilliseconds));
}
