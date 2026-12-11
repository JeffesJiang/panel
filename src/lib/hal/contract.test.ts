import i18next from "i18next";
import { describe, expect, expectTypeOf, it } from "vitest";

import rawFixture from "../../../fixtures/contract/mock-snapshot.json";
import type {
  CpuInfo,
  Confidence,
  FieldBag,
  FieldError,
  MemoryInfo,
  ModuleDataMap,
  ModuleId,
  MotherboardInfo,
  OsInfo,
  Privilege,
  Source,
  Unit,
} from "./types";
import { toFieldId } from "./types";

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

expectTypeOf<Unit>().toEqualTypeOf<(typeof UNITS)[number]>();
expectTypeOf<Privilege>().toEqualTypeOf<(typeof PRIVILEGES)[number]>();
expectTypeOf<Source>().toEqualTypeOf<(typeof SOURCES)[number]>();
expectTypeOf<Confidence>().toEqualTypeOf<(typeof CONFIDENCES)[number]>();
expectTypeOf<FieldError>().toEqualTypeOf<(typeof ERRORS)[number]>();

/** 数据是「多块同类硬件的列表」的模块；其余模块的数据都是一个对象。 */
const LIST_MODULES = ["gpu"] as const satisfies readonly ModuleId[];
type ObjectModule = Exclude<ModuleId, (typeof LIST_MODULES)[number]>;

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
  memory: { totalPhysical: true, availablePhysical: true, timing: true },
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

// 对象型模块的 DTO，每个属性都必须是字段信封——界面才能不区分模块地逐个渲染。
// 往这些 DTO 里加一个裸值，下面这个常量会直接编译失败。
const OBJECT_DTOS: { [M in ObjectModule]: [dto: ModuleDataMap[M] & FieldBag] }[ObjectModule][] = [
  [{} as OsInfo],
  [{} as CpuInfo],
  [{} as MemoryInfo],
  [{} as MotherboardInfo],
];

const MODULES = Object.keys(DTO_KEYS) as ModuleId[];
const isListModule = (module: ModuleId): boolean =>
  (LIST_MODULES as readonly ModuleId[]).includes(module);

interface Envelope {
  value: unknown;
  unit: string;
  source: string;
  confidence: string;
  error: string | null;
  privilege: string;
  sensitive: boolean;
}

interface Snapshot {
  scannedAt: number;
  module: string;
  /** 对象型模块是一个对象；列表型模块是「对象数组」，每个对象是一项硬件。 */
  data: Record<string, Envelope> | Array<Record<string, Envelope>>;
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
function itemsOf(data: Snapshot["data"] | undefined): Array<[number | null, Record<string, Envelope>]> {
  if (Array.isArray(data)) {
    return data.map((item, index) => [index + 1, item]);
  }
  return data ? [[null, data]] : [];
}

describe("契约样例文件", () => {
  it("是当前 schema 版本、由 mock provider 生成的", () => {
    expect(fixture.schemaVersion).toBe(3);
    expect(fixture.provider).toBe("mock");
  });

  it("对象型模块的每个 DTO 都是字段信封的集合（编译期检查）", () => {
    // 真正的检查发生在类型检查阶段：`OBJECT_DTOS` 能编译过，就说明四个 DTO 都满足 `FieldBag`。
    expect(OBJECT_DTOS).toHaveLength(4);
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
});

const ENVELOPES = SAMPLES.flatMap(([sample, snapshots]) =>
  MODULES.flatMap((module) =>
    itemsOf(snapshots[module]?.data).flatMap(([index, fields]) =>
      Object.entries(fields).map(
        ([key, envelope]) => [sample, `${module}${index === null ? "" : `#${index}`}.${key}`, envelope] as const,
      ),
    ),
  ),
);

describe("字段信封（§8.2.1）", () => {
  it("样例覆盖了每一个字段，并且两种状态都有", () => {
    const fieldsPerSample = MODULES.reduce((sum, module) => sum + Object.keys(DTO_KEYS[module]).length, 0);
    expect(ENVELOPES).toHaveLength(fieldsPerSample * SAMPLES.length);
  });

  it.each(ENVELOPES)("%s / %s", (_sample, _field, envelope) => {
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

    // 值的类型：字符串、数字、布尔，或数字数组。
    if (envelope.value !== null) {
      const value: unknown = envelope.value;
      const valid =
        typeof value === "string" ||
        typeof value === "number" ||
        typeof value === "boolean" ||
        (Array.isArray(value) && value.every((item) => typeof item === "number"));
      expect(valid, `值的类型不对：${JSON.stringify(value)}`).toBe(true);
    }
  });

  it("主板序列号标为敏感；安全启动是布尔值", () => {
    const pick = (sample: string, key: string): Envelope | undefined =>
      ENVELOPES.find(([name, field]) => name === sample && field === key)?.[2];
    expect(pick("正常", "motherboard.serialNumber")).toMatchObject({
      sensitive: true,
      error: null,
    });
    expect(pick("正常", "motherboard.secureBoot")).toMatchObject({
      value: true,
      sensitive: false,
      source: "registry",
    });
    // 传统 BIOS 的机器没有安全启动这回事。
    expect(pick("降级", "motherboard.secureBoot")).toMatchObject({
      value: null,
      error: "notSupported",
    });
  });

  it("需要 ring0 驱动的字段以 NotImplemented 降级（Q8 方案 A）", () => {
    const adminPlusRing0Fields = ENVELOPES.filter(([, , envelope]) => envelope.privilege === "adminPlusRing0");
    expect(adminPlusRing0Fields.length).toBeGreaterThan(0);
    for (const [, field, envelope] of adminPlusRing0Fields) {
      expect(envelope.error, field).toBe("notImplemented");
    }
  });

  it("厂商表里没有的厂商：值只是原始标识，并标记为未识别（NFR-17）", () => {
    const [, , vendor] = ENVELOPES.find(([sample, field]) => sample === "降级" && field === "gpu#1.vendor") ?? [];
    expect(vendor).toMatchObject({ value: "1A2B", source: "dxgi", confidence: "unknown" });
  });
});

describe.each(["zh-CN", "en"])("%s 文案", (lng) => {
  it.each(MODULES)("%s 的每个字段都有名称", (module) => {
    for (const key of Object.keys(DTO_KEYS[module])) {
      const labelKey = `fields.${module}.${toFieldId(key)}`;
      expect(i18next.exists(labelKey, { lng }), labelKey).toBe(true);
      expect(String(i18next.t(labelKey, { lng }))).not.toBe(labelKey);
    }
  });
});
