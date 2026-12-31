/**
 * 与 Rust 侧 `crates/hal-core` 的 DTO 一一对应。
 *
 * 这里的形状不是凭手写保证的：`src/lib/hal/contract.test.ts` 会拿 Rust 实际序列化出来的样例文件
 * 逐字段核对。
 */

/**
 * 物理单位。数值一般是基单位（字节、Hz、°C…），换算成展示单位在 `format.ts` 里做；
 * 例外是固件直接以毫单位给出的量（毫伏）和按传输次数计的速率（MT/s）。
 */
export type Unit =
  | "none"
  | "byte"
  | "hertz"
  | "celsius"
  | "volt"
  | "watt"
  | "percent"
  | "second"
  | "milliwattHour"
  | "millivolt"
  | "transferPerSecond";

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

/*
 * 枚举。取值是 Rust 侧序列化出来的字符串，原样照抄。
 * 样例里出现过的每个取值都必须有文案，由 `contract.test.ts` 核对（文案键见下面的 `ENUM_FIELDS`）。
 */

/** 固件类型（`GetFirmwareType`）。 */
export type FirmwareType = "uefi" | "legacy";

/** 内存类型（SMBIOS 类型 17 的 Memory Type，规范表 78）。 */
export type MemoryType =
  | "sdram"
  | "ddr"
  | "ddr2"
  | "ddr3"
  | "ddr4"
  | "ddr5"
  | "lpddr"
  | "lpddr2"
  | "lpddr3"
  | "lpddr4"
  | "lpddr5";

/** 通道模式。 */
export type ChannelMode = "single" | "dual" | "triple" | "quad";

/** 插槽里有没有内存条。 */
export type MemorySlotState = "populated" | "empty";

/** 一个内存插槽。固件为每个插槽报告一条记录，无论里面有没有内存条。 */
export type MemorySlot = {
  /** 位置。有些固件给每个插槽起的名字相同，要靠 `bank` 区分。 */
  locator: FieldValue<string>;
  /** 通道。 */
  bank: FieldValue<string>;
  state: FieldValue<MemorySlotState>;
};

/** 一根已安装的内存条。 */
export type MemoryModule = {
  /** 所在插槽的位置。 */
  locator: FieldValue<string>;
  /** 所在插槽的通道。 */
  bank: FieldValue<string>;
  capacity: FieldValue<number>;
  /** 配置速率：开机时内存控制器实际使用的速率。 */
  speed: FieldValue<number>;
  memoryType: FieldValue<MemoryType>;
  /** 配置电压。 */
  voltage: FieldValue<number>;
  /** 模组厂。 */
  manufacturer: FieldValue<string>;
  partNumber: FieldValue<string>;
  serialNumber: FieldValue<string>;
};

export type MemoryInfo = {
  totalPhysical: FieldValue<number>;
  availablePhysical: FieldValue<number>;
  /** 各根内存条共同的类型；不一致时无法识别。 */
  memoryType: FieldValue<MemoryType>;
  /** 等效速率：各根相同时直接取用，不一致时取最慢的一根（估算）。 */
  speed: FieldValue<number>;
  /** 通道模式，按插槽布局推断，可能误判。 */
  channelMode: FieldValue<ChannelMode>;
  slotCount: FieldValue<number>;
  /** 每个插槽有没有插内存条。 */
  slots: FieldValue<MemorySlot[]>;
  /** 已安装的每根内存条。 */
  modules: FieldValue<MemoryModule[]>;
  /** 时序，依次为 CL、tRCD、tRP、tRAS。 */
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
  firmwareType: FieldValue<FirmwareType>;
  secureBoot: FieldValue<boolean>;
};

/*
 * 两张跨语言的对照表，键都是契约里的字段 id（`<DTO 名>.<字段名>`，均为 snake_case）。
 * Rust 侧改了 DTO 而这里没跟上时，`contract.test.ts` 会失败。
 */

/** 取值是枚举的字段 → 它属于哪个枚举，也就是文案键 `value.<枚举>` 的后半段。 */
export const ENUM_FIELDS: Readonly<Record<string, string>> = {
  "motherboard.firmware_type": "firmwareType",
  "memory.memory_type": "memoryType",
  "memory.channel_mode": "channelMode",
  "memory_module.memory_type": "memoryType",
  "memory_slot.state": "memorySlotState",
};

/**
 * 值是一个列表、而且列表里每一项又是一组字段（一个 DTO）的字段 → 那个 DTO 的名字。
 * 它也是列表项字段文案键的前缀（`fields.<DTO 名>.<字段名>`）。
 */
export const LIST_FIELDS: Readonly<Record<string, string>> = {
  "memory.slots": "memory_slot",
  "memory.modules": "memory_module",
};

/** 一个字段的值如果是上面说的那种列表，返回每一项的 DTO 名；否则是 `null`。 */
export function nestedDto(fieldId: string, field: FieldValue<unknown>): string | null {
  const dto = LIST_FIELDS[fieldId];
  if (dto === undefined || !Array.isArray(field.value)) {
    return null;
  }
  // 空列表也算这一类：形状只在有内容时才查得出来。
  return field.value.length === 0 || field.value.every(isFieldBag) ? dto : null;
}

/** 一个枚举取值对应的文案键；这个字段不是枚举，或者值不是字符串时是 `null`。 */
export function enumLabelKey(fieldId: string | undefined, value: unknown): string | null {
  const name = fieldId === undefined ? undefined : ENUM_FIELDS[fieldId];
  return name !== undefined && typeof value === "string" ? `value.${name}.${value}` : null;
}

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
