import i18next from "i18next";
import { describe, expect, expectTypeOf, it } from "vitest";

import rawFixture from "../../../fixtures/contract/mock-snapshot.json";
import { ENUM_FIELDS, LIST_FIELDS, toFieldId } from "./types";
import type {
  ChannelMode,
  CpuInfo,
  Confidence,
  FieldBag,
  FieldError,
  FirmwareType,
  MemoryInfo,
  MemoryModule,
  MemorySlot,
  MemorySlotState,
  MemoryType,
  ModuleDataMap,
  ModuleId,
  MotherboardInfo,
  OsInfo,
  Privilege,
  Source,
  Unit,
} from "./types";

/*
 * 跨语言契约：Rust 侧的 mock provider 在 `cargo test -p hal-core` 时把自己的实际输出
 * 写到 `fixtures/contract/mock-snapshot.json`，这里拿它逐字段核对前端类型（需求文档 §5.2、NFR-24）。
 * Rust 侧改了枚举或字段名而这个文件被重新生成后，这里会立刻失败。
 */

// 下面每个清单都必须和对应的联合类型一字不差：类型在 `tsc` 里核对（expectTypeOf），
// 样例文件里的取值在运行时核对。
const UNITS = [
  "none",
  "byte",
  "hertz",
  "celsius",
  "volt",
  "watt",
  "percent",
  "second",
  "milliwattHour",
  "millivolt",
  "transferPerSecond",
] as const;
const PRIVILEGES = ["user", "admin", "adminPlusRing0"] as const;
const SOURCES = [
  "cpuid",
  "windowsApi",
  "wmi",
  "registry",
  "setupApi",
  "smBios",
  "pdh",
  "dxgi",
  "wlan",
  "batteryIoctl",
  "storageIoctl",
  "vendorLib",
  "ring0",
  "staticDb",
  "externalApi",
  "eventLog",
  "powerApi",
] as const;
const CONFIDENCES = ["exact", "derived", "estimated", "unknown"] as const;
const ERRORS = [
  "unavailable",
  "permissionDenied",
  "notImplemented",
  "notSupported",
  "unknown",
] as const;
const FIRMWARE_TYPES = ["uefi", "legacy"] as const;
const MEMORY_TYPES = [
  "sdram",
  "ddr",
  "ddr2",
  "ddr3",
  "ddr4",
  "ddr5",
  "lpddr",
  "lpddr2",
  "lpddr3",
  "lpddr4",
  "lpddr5",
] as const;
const CHANNEL_MODES = ["single", "dual", "triple", "quad"] as const;
const SLOT_STATES = ["populated", "empty"] as const;

expectTypeOf<Unit>().toEqualTypeOf<(typeof UNITS)[number]>();
expectTypeOf<Privilege>().toEqualTypeOf<(typeof PRIVILEGES)[number]>();
expectTypeOf<Source>().toEqualTypeOf<(typeof SOURCES)[number]>();
expectTypeOf<Confidence>().toEqualTypeOf<(typeof CONFIDENCES)[number]>();
expectTypeOf<FieldError>().toEqualTypeOf<(typeof ERRORS)[number]>();
expectTypeOf<FirmwareType>().toEqualTypeOf<(typeof FIRMWARE_TYPES)[number]>();
expectTypeOf<MemoryType>().toEqualTypeOf<(typeof MEMORY_TYPES)[number]>();
expectTypeOf<ChannelMode>().toEqualTypeOf<(typeof CHANNEL_MODES)[number]>();
expectTypeOf<MemorySlotState>().toEqualTypeOf<(typeof SLOT_STATES)[number]>();

/** 每个枚举的全部取值。键就是文案键 `value.<枚举>` 的后半段。 */
const ENUM_VALUES = {
  firmwareType: FIRMWARE_TYPES,
  memoryType: MEMORY_TYPES,
  channelMode: CHANNEL_MODES,
  memorySlotState: SLOT_STATES,
} as const;

/** 数据是「多块同类硬件的列表」的模块；其余模块的数据都是一个对象。 */
const LIST_MODULES = ["gpu"] as const satisfies readonly ModuleId[];

/** 一个模块里「一项硬件」的 DTO 类型：列表型模块取列表元素，其余就是模块数据本身。 */
type ItemOf<M extends ModuleId> = ModuleDataMap[M] extends readonly unknown[]
  ? ModuleDataMap[M][number]
  : ModuleDataMap[M];

// 每个模块的一项硬件有哪些字段。`satisfies` 同时保证「没漏字段」和「没多写字段」。
const DTO_KEYS = {
  os: {
    name: true,
    displayVersion: true,
    build: true,
    arch: true,
    deviceName: true,
    userName: true,
  },
  cpu: { model: true, physicalCores: true, logicalProcessors: true, packagePower: true },
  memory: {
    totalPhysical: true,
    availablePhysical: true,
    memoryType: true,
    speed: true,
    channelMode: true,
    slotCount: true,
    slots: true,
    modules: true,
    timing: true,
  },
  gpu: { model: true, vendor: true, deviceId: true, dedicatedMemory: true, sharedMemory: true },
  motherboard: {
    manufacturer: true,
    model: true,
    version: true,
    serialNumber: true,
    biosVendor: true,
    biosVersion: true,
    biosDate: true,
    firmwareType: true,
    secureBoot: true,
  },
} satisfies { [M in ModuleId]: Record<keyof ItemOf<M>, true> };

/** 嵌在字段值里的列表（插槽、内存条），每一项的 DTO 类型。 */
const NESTED_DTO_TYPES = {
  memory_slot: {} as MemorySlot & FieldBag,
  memory_module: {} as MemoryModule & FieldBag,
};

// 上面每个 DTO 有哪些字段。`satisfies` 同样同时保证「没漏字段」和「没多写字段」。
const NESTED_KEYS = {
  memory_slot: { locator: true, bank: true, state: true },
  memory_module: {
    locator: true,
    bank: true,
    capacity: true,
    speed: true,
    memoryType: true,
    voltage: true,
    manufacturer: true,
    partNumber: true,
    serialNumber: true,
  },
} satisfies {
  [D in keyof typeof NESTED_DTO_TYPES]: Record<keyof (typeof NESTED_DTO_TYPES)[D], true>;
};

const NESTED_KEY_LISTS: Readonly<Record<string, readonly string[]>> = {
  memory_slot: Object.keys(NESTED_KEYS.memory_slot),
  memory_module: Object.keys(NESTED_KEYS.memory_module),
};

// 对象型模块的 DTO 和嵌套列表项的 DTO，每个属性都必须是字段信封——界面才能不区分模块地逐个渲染。
// 往这些 DTO 里加一个裸值，下面这个常量会直接编译失败。
const FIELD_BAG_DTOS: FieldBag[] = [
  {} as OsInfo,
  {} as CpuInfo,
  {} as MemoryInfo,
  {} as MotherboardInfo,
  ...Object.values(NESTED_DTO_TYPES),
];

const MODULES = Object.keys(DTO_KEYS) as ModuleId[];
const isListModule = (module: ModuleId): boolean =>
  (LIST_MODULES as readonly ModuleId[]).includes(module);

/** 每个 DTO（模块自己的，或者嵌套列表项的）有哪些字段，文案测试按它逐个核对。 */
const LABELLED: ReadonlyArray<readonly [dto: string, keys: readonly string[]]> = [
  ...MODULES.map((module) => [module, Object.keys(DTO_KEYS[module])] as const),
  ...Object.entries(NESTED_KEY_LISTS),
];

interface Envelope {
  value: unknown;
  unit: string;
  source: string;
  confidence: string;
  error: string | null;
  privilege: string;
  sensitive: boolean;
}

/** 「字段信封的集合」：对象型模块的数据、列表型模块里的一项、嵌套列表里的一项。 */
type Bag = Record<string, Envelope>;

interface Snapshot {
  scannedAt: number;
  module: string;
  /** 对象型模块是一个对象；列表型模块是「对象数组」，每个对象是一项硬件。 */
  data: Bag | Bag[];
}

interface Fixture {
  schemaVersion: number;
  provider: string;
  /** 一切正常的样例。 */
  modules: Partial<Record<ModuleId, Snapshot>>;
  /** 各字段分别处于不同降级状态的样例。 */
  states: Partial<Record<ModuleId, Snapshot>>;
}

// 这里刻意先当成「什么都不是」的形状，再由下面的断言逐项核实。
const fixture = rawFixture as unknown as Fixture;

const SAMPLES: ReadonlyArray<readonly [string, Fixture["modules"] | Fixture["states"]]> = [
  ["正常", fixture.modules],
  ["降级", fixture.states],
];

/** 把一个模块的数据拆成「第几项硬件 → 它的字段」。对象型模块只有一项，不编号。 */
function itemsOf(data: Snapshot["data"] | undefined): Array<[number | null, Bag]> {
  if (Array.isArray(data)) {
    return data.map((item, index) => [index + 1, item]);
  }
  return data ? [[null, data]] : [];
}

interface Collected {
  /** 在哪份样例的哪个位置。断言失败时用来说明是哪个字段。 */
  where: string;
  /** 字段所属的 DTO，也就是文案键 `fields.<DTO>.<字段名>` 的前缀。 */
  dto: string;
  /** 字段在契约里的 id：`<DTO>.<字段名>`。 */
  fieldId: string;
  envelope: Envelope;
}

/** 把一项硬件的字段摊平。值是嵌套列表的字段，列表里每一项的字段也一起摊进来。 */
function collect(dto: string, bag: Bag, where: string, out: Collected[]): void {
  for (const [key, envelope] of Object.entries(bag)) {
    const fieldId = `${dto}.${toFieldId(key)}`;
    const itemDto = Array.isArray(envelope.value) ? LIST_FIELDS[fieldId] : undefined;
    out.push({ where, dto, fieldId, envelope });
    if (itemDto === undefined) {
      continue;
    }
    // 列表项是不是合法的 DTO，由下面的结构测试单独核对。
    (envelope.value as Bag[]).forEach((item, index) => {
      collect(itemDto, item, `${where} ${fieldId}#${index + 1}`, out);
    });
  }
}

describe("契约样例文件", () => {
  it("是当前 schema 版本、由 mock provider 生成的", () => {
    expect(fixture.schemaVersion).toBe(4);
    expect(fixture.provider).toBe("mock");
  });

  it("对象型模块与嵌套列表项的每个 DTO 都是字段信封的集合（编译期检查）", () => {
    // 真正的检查发生在类型检查阶段：`FIELD_BAG_DTOS` 能编译过，就说明这些 DTO 都满足 `FieldBag`。
    expect(FIELD_BAG_DTOS).toHaveLength(6);
  });

  it("对照表：枚举名和嵌套列表项的 DTO 名都真实存在", () => {
    for (const name of Object.values(ENUM_FIELDS)) {
      expect(Object.keys(ENUM_VALUES), `ENUM_FIELDS 里的 ${name}`).toContain(name);
    }
    const used = Object.values(LIST_FIELDS);
    for (const itemDto of used) {
      expect(Object.keys(NESTED_KEY_LISTS), `LIST_FIELDS 里的 ${itemDto}`).toContain(itemDto);
    }
    // 反过来：每个嵌套的 DTO 都有字段在用。
    for (const itemDto of Object.keys(NESTED_KEY_LISTS)) {
      expect(used).toContain(itemDto);
    }
  });

  it.each(SAMPLES)("%s 样例里有全部五个模块", (_name, snapshots) => {
    for (const module of MODULES) {
      const snapshot = snapshots[module];
      expect(snapshot, module).toBeDefined();
      expect(snapshot?.module).toBe(module);
      expect(Number.isInteger(snapshot?.scannedAt), module).toBe(true);
    }
  });

  it.each(SAMPLES)("%s 样例：列表型模块的数据是数组，其余是对象", (_name, snapshots) => {
    for (const module of MODULES) {
      expect(Array.isArray(snapshots[module]?.data), module).toBe(isListModule(module));
    }
  });

  it.each(SAMPLES)("%s 样例的每一项硬件，字段都和前端的 DTO 一一对应", (_name, snapshots) => {
    for (const module of MODULES) {
      const items = itemsOf(snapshots[module]?.data);
      expect(items.length, module).toBeGreaterThan(0);
      for (const [index, fields] of items) {
        expect(Object.keys(fields).sort(), `${module} 第 ${index ?? 1} 项`).toEqual(
          Object.keys(DTO_KEYS[module]).sort(),
        );
      }
    }
  });

  it.each(SAMPLES)("%s 样例：嵌在字段值里的列表，每一项的字段也和 DTO 一一对应", (_name, snapshots) => {
    for (const module of MODULES) {
      for (const [, bag] of itemsOf(snapshots[module]?.data)) {
        for (const [key, envelope] of Object.entries(bag)) {
          if (!Array.isArray(envelope.value)) {
            continue;
          }
          // 值是数组的字段只有两种：数字数组（时序），或者登记过的嵌套列表。
          if (typeof envelope.value[0] !== "object") {
            continue;
          }
          const fieldId = `${module}.${toFieldId(key)}`;
          const itemDto = LIST_FIELDS[fieldId];
          expect(itemDto, `${fieldId} 是没登记的嵌套列表`).toBeDefined();
          const expected = [...(NESTED_KEY_LISTS[itemDto ?? ""] ?? [])].sort();
          expect(expected, fieldId).toBeDefined();
          envelope.value.forEach((item: unknown, itemIndex) => {
            const itemBag = item as Bag;
            expect(Object.keys(itemBag).sort(), `${fieldId} 第 ${itemIndex + 1} 项`).toEqual(expected);
          });
        }
      }
    }
    // 两个样例都真的有嵌套列表，上面的检查不是空跑。
    expect(fixture.modules?.memory?.data).toMatchObject({ slots: { value: expect.any(Array) } });
    expect(fixture.states?.memory?.data).toMatchObject({ modules: { value: expect.any(Array) } });
  });
});

const ENVELOPES: Collected[] = SAMPLES.flatMap(([sample, snapshots]) =>
  MODULES.flatMap((module) =>
    itemsOf(snapshots[module]?.data).flatMap(([index, bag]) => {
      const collected: Collected[] = [];
      collect(module, bag, `${sample} / ${module}${index === null ? "" : `#${index}`}`, collected);
      return collected;
    }),
  ),
);

describe("字段信封（§8.2.1）", () => {
  it("样例覆盖了每一个字段，嵌套列表里的也算，并且两种状态都有", () => {
    const fieldsPerSample = MODULES.reduce(
      (sum, module) => sum + Object.keys(DTO_KEYS[module]).length,
      0,
    );
    // 列表字段本身的信封已经算在上面（它们是 DTO 的字段）；这里补的是列表里每一项的字段：
    // 正常样例 4 个插槽 × 3 个字段 + 2 根内存条 × 9 个字段，降级样例 2 × 3 + 1 × 9。
    const nested = (4 * 3 + 2 * 9) + (2 * 3 + 1 * 9);
    expect(ENVELOPES).toHaveLength(fieldsPerSample * SAMPLES.length + nested);
  });

  it.each(ENVELOPES)("$where / $fieldId", ({ envelope }: Collected) => {
    // 信封固定七个属性，不多不少。
    expect(Object.keys(envelope).sort()).toEqual(
      ["confidence", "error", "privilege", "sensitive", "source", "unit", "value"].sort(),
    );

    // 值与原因恰有其一。
    expect(envelope.value === null || envelope.error === null, "value 与 error 不能同时有").toBe(true);
    expect(envelope.value !== null || envelope.error !== null, "value 与 error 不能都没有").toBe(true);

    // 没值时，source / confidence 是「权限或驱动具备后可达到的期望值」，也要合法。
    expect(UNITS).toContain(envelope.unit);
    expect(SOURCES).toContain(envelope.source);
    expect(CONFIDENCES).toContain(envelope.confidence);
    expect(PRIVILEGES).toContain(envelope.privilege);
    expect(typeof envelope.sensitive).toBe("boolean");
    if (envelope.error !== null) {
      expect(ERRORS).toContain(envelope.error);
    }

    // 值的类型：字符串、数字、布尔，或者数字数组。嵌套列表（对象数组）的形状由上面的结构测试核对。
    if (envelope.value !== null && !Array.isArray(envelope.value)) {
      const value: unknown = envelope.value;
      expect(
        typeof value === "string" || typeof value === "number" || typeof value === "boolean",
        `值的类型不对：${JSON.stringify(value)}`,
      ).toBe(true);
    }
  });

  /** 某份样例里某个字段（可能出现在多根内存条上）的全部信封。 */
  const fieldsOf = (sample: string, fieldId: string): Collected[] =>
    ENVELOPES.filter((item) => item.where.startsWith(`${sample} / `) && item.fieldId === fieldId);

  it("主板序列号标为敏感；安全启动是布尔值；固件类型是枚举", () => {
    expect(fieldsOf("正常", "motherboard.serial_number")[0]?.envelope).toMatchObject({
      sensitive: true,
      error: null,
    });
    expect(fieldsOf("正常", "motherboard.secure_boot")[0]?.envelope).toMatchObject({
      value: true,
      sensitive: false,
      source: "registry",
    });
    // 传统 BIOS 的机器没有安全启动这回事。
    expect(fieldsOf("降级", "motherboard.secure_boot")[0]?.envelope).toMatchObject({
      value: null,
      error: "notSupported",
    });
    expect(fieldsOf("正常", "motherboard.firmware_type")[0]?.envelope).toMatchObject({
      value: "uefi",
      unit: "none",
    });
    expect(fieldsOf("降级", "motherboard.firmware_type")[0]?.envelope).toMatchObject({
      value: "legacy",
    });
  });

  it("内存：速率以每秒传输次数计，电压以毫伏计，通道模式是推断出来的", () => {
    expect(fieldsOf("正常", "memory.speed")[0]?.envelope).toMatchObject({
      value: 5_600_000_000,
      unit: "transferPerSecond",
      confidence: "exact",
    });
    expect(fieldsOf("正常", "memory.channel_mode")[0]?.envelope).toMatchObject({
      value: "dual",
      confidence: "estimated",
    });
    expect(fieldsOf("正常", "memory.memory_type")[0]?.envelope).toMatchObject({
      value: "ddr5",
      confidence: "exact",
    });
    expect(fieldsOf("正常", "memory_module.capacity")[0]?.envelope).toMatchObject({
      value: 17_179_869_184,
      unit: "byte",
    });
    expect(fieldsOf("正常", "memory_module.voltage")[0]?.envelope).toMatchObject({
      value: 1100,
      unit: "millivolt",
    });
    // 每根内存条的序列号都是敏感信息。
    const serials = fieldsOf("正常", "memory_module.serial_number");
    expect(serials).toHaveLength(2);
    for (const { envelope } of serials) {
      expect(envelope).toMatchObject({ sensitive: true, error: null, source: "smBios" });
    }
    expect(fieldsOf("正常", "memory_slot.state")).toHaveLength(4);
    // 降级样例：固件没给通道名，这台机器的表里也没有速率和电压。
    expect(fieldsOf("降级", "memory_module.bank")[0]?.envelope).toMatchObject({
      value: null,
      error: "unknown",
    });
    expect(fieldsOf("降级", "memory_module.speed")[0]?.envelope).toMatchObject({
      value: null,
      error: "notSupported",
    });
  });

  it("枚举字段的取值都在联合类型里，并且有文案", () => {
    // 样例里出现过的取值。
    for (const { fieldId, envelope, where } of ENVELOPES) {
      const name = ENUM_FIELDS[fieldId];
      if (name === undefined || envelope.value === null) {
        continue;
      }
      const variants = ENUM_VALUES[name as keyof typeof ENUM_VALUES] ?? [];
      expect(variants, `${where}：${fieldId} 用到的枚举 ${name}`).not.toHaveLength(0);
      expect(variants, `${where}：${fieldId}`).toContain(envelope.value);
    }
    // 联合类型里的每个取值都有文案，不只是样例里出现过的那些。
    for (const [name, variants] of Object.entries(ENUM_VALUES) as Array<[string, readonly string[]]>) {
      for (const variant of variants) {
        for (const lng of ["zh-CN", "en"]) {
          const key = `value.${name}.${variant}`;
          expect(i18next.exists(key, { lng }), `${key}（${lng}）`).toBe(true);
        }
      }
    }
  });

  it("需要 ring0 驱动的字段以 NotImplemented 降级（Q8 方案 A）", () => {
    const adminPlusRing0Fields = ENVELOPES.filter(
      ({ envelope }) => envelope.privilege === "adminPlusRing0",
    );
    expect(adminPlusRing0Fields.length).toBeGreaterThan(0);
    for (const { where, fieldId, envelope } of adminPlusRing0Fields) {
      expect(envelope.error, `${where} / ${fieldId}`).toBe("notImplemented");
    }
  });

  it("厂商表里没有的厂商：值只是原始标识，并标记为未识别（NFR-17）", () => {
    const vendor = ENVELOPES.find(
      (item) => item.where === "降级 / gpu#1" && item.fieldId === "gpu.vendor",
    )?.envelope;
    expect(vendor).toMatchObject({ value: "1A2B", source: "dxgi", confidence: "unknown" });
  });
});

describe.each(["zh-CN", "en"])("%s 文案", (lng) => {
  it.each(LABELLED)("%s 的每个字段都有名称", (dto, keys) => {
    for (const key of keys) {
      const labelKey = `fields.${dto}.${toFieldId(key)}`;
      expect(i18next.exists(labelKey, { lng }), labelKey).toBe(true);
      expect(String(i18next.t(labelKey, { lng }))).not.toBe(labelKey);
    }
  });

  it("嵌套列表里的每一项都有名称（分组标题用）", () => {
    for (const itemDto of Object.keys(NESTED_KEY_LISTS)) {
      const key = `common.items.${itemDto}`;
      expect(i18next.exists(key, { lng }), key).toBe(true);
    }
  });
});
