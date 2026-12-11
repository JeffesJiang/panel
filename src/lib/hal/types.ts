/**
 * 与 Rust 侧 `crates/hal-core` 的 DTO 一一对应。
 *
 * 这里的形状不是凭手写保证的：`src/lib/hal/contract.test.ts` 会拿 Rust 实际序列化出来的样例文件
 * 逐字段核对。
 */

/** 物理单位。数值一律是基单位（字节、Hz、°C…），换算成展示单位在 `format.ts` 里做。 */
export type Unit =
  | "none"
  | "byte"
  | "hertz"
  | "celsius"
  | "volt"
  | "watt"
  | "percent"
  | "second"
  | "milliwattHour";

/** 读取该字段所需的权限（需求文档 §8.3.1）。 */
export type Privilege = "user" | "admin" | "adminPlusRing0";

export type Source =
  | "cpuid"
  | "windowsApi"
  | "wmi"
  | "registry"
  | "setupApi"
  | "smBios"
  | "pdh"
  | "dxgi"
  | "wlan"
  | "batteryIoctl"
  | "storageIoctl"
  | "vendorLib"
  | "ring0"
  | "staticDb"
  | "externalApi"
  | "eventLog"
  | "powerApi";

/** 值的可信程度。 */
export type Confidence = "exact" | "derived" | "estimated" | "unknown";

/** 字段读不到的原因（需求文档 §8.2.1）。 */
export type FieldError = "unavailable" | "permissionDenied" | "notImplemented" | "notSupported" | "unknown";

/**
 * 一个字段的值与它的元数据。
 *
 * `value` 与 `error` 恰有其一：读到了就有值，没读到就有原因。
 */
export interface FieldValue<T> {
  value: T | null;
  unit: Unit;
  source: Source;
  confidence: Confidence;
  error: FieldError | null;
  privilege: Privilege;
  /** 序列号、地址、用户名等，导出时默认脱敏（FR-12-5）。 */
  sensitive: boolean;
}

/**
 * 各个 DTO 都写成对象字面量类型（而不是 `interface`）：只有前者自带索引签名，
 * 才能被类型系统认定满足 `FieldBag`（「每个属性都是字段信封」）。
 */
export type OsInfo = {
  name: FieldValue<string>;
  displayVersion: FieldValue<string>;
  build: FieldValue<string>;
  arch: FieldValue<string>;
  deviceName: FieldValue<string>;
  userName: FieldValue<string>;
};

export type CpuInfo = {
  model: FieldValue<string>;
  physicalCores: FieldValue<number>;
  logicalProcessors: FieldValue<number>;
  packagePower: FieldValue<number>;
};

export type MemoryInfo = {
  totalPhysical: FieldValue<number>;
  availablePhysical: FieldValue<number>;
  timing: FieldValue<number[]>;
};

/** 一块显卡。一台机器可能有多块，所以模块数据是它的列表。 */
export type GpuAdapter = {
  model: FieldValue<string>;
  vendor: FieldValue<string>;
  deviceId: FieldValue<string>;
  dedicatedMemory: FieldValue<number>;
  sharedMemory: FieldValue<number>;
};

/** 主板与 BIOS。 */
export type MotherboardInfo = {
  manufacturer: FieldValue<string>;
  model: FieldValue<string>;
  version: FieldValue<string>;
  serialNumber: FieldValue<string>;
  biosVendor: FieldValue<string>;
  biosVersion: FieldValue<string>;
  biosDate: FieldValue<string>;
  /** `UEFI` 或 `Legacy BIOS`。 */
  firmwareType: FieldValue<string>;
  secureBoot: FieldValue<boolean>;
};

export type ModuleDataMap = {
  os: OsInfo;
  cpu: CpuInfo;
  memory: MemoryInfo;
  gpu: GpuAdapter[];
  motherboard: MotherboardInfo;
};

export type ModuleId = keyof ModuleDataMap;
export type ModuleDto<M extends ModuleId> = ModuleDataMap[M];

/** 一个模块某次扫描的结果。 */
export type ModuleSnapshot<M extends ModuleId = ModuleId> = {
  /** 采集时间，Unix 毫秒。 */
  scannedAt: number;
  module: M;
  data: ModuleDto<M>;
};

/** Rust 侧 `ProviderError`：整个模块都拿不到时才会出现。 */
export interface ProviderError {
  module: ModuleId;
  message: string;
}

/** DTO 的属性名（camelCase）转成 Rust 侧的字段 id（snake_case），用来查找翻译文案。 */
export function toFieldId(property: string): string {
  return property.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`);
}

/** 「字段信封的集合」：对象型模块的 DTO，或者列表型模块里的一项。 */
export type FieldBag = Record<string, FieldValue<unknown>>;

/** 模块数据是多块同类硬件的列表（例如显卡）。 */
export function isFieldBagList(data: unknown): data is FieldBag[] {
  return Array.isArray(data) && data.length > 0 && data.every(isFieldBag);
}

/** 模块数据是一个对象，每个属性都是字段信封。 */
export function isFieldBag(data: unknown): data is FieldBag {
  return (
    typeof data === "object" &&
    data !== null &&
    !Array.isArray(data) &&
    Object.values(data).length > 0 &&
    Object.values(data).every(isEnvelope)
  );
}

// 这两个收窄函数只检查形状够不够用来渲染：数据和类型都是我们自己维护的，
// 完整的逐字段核对在 `contract.test.ts` 里对契约样例做。
function isEnvelope(value: unknown): value is FieldValue<unknown> {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const envelope: Partial<FieldValue<unknown>> = value;
  return (
    "value" in envelope &&
    typeof envelope.unit === "string" &&
    typeof envelope.source === "string" &&
    typeof envelope.confidence === "string" &&
    "error" in envelope
  );
}

/** 把一个字段信封的集合拆成「属性名 → 字段信封」的列表，界面不区分模块地逐个渲染。 */
export function fieldEntries(bag: FieldBag): Array<[string, FieldValue<unknown>]> {
  return Object.entries(bag);
}
