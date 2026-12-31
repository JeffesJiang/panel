import { describe, expect, it } from "vitest";

import { formatBytes, formatField, formatHertz, formatNumber, formatTime, formatValue } from "./format";

describe("formatBytes", () => {
  it("用二进制单位换算", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(1023)).toBe("1023 B");
    expect(formatBytes(1024)).toBe("1.00 KiB");
    expect(formatBytes(33_489_879_040)).toBe("31.19 GiB");
    expect(formatBytes(1024 ** 5)).toBe("1.00 PiB");
  });

  it("超过最大单位后不再进位", () => {
    expect(formatBytes(5 * 1024 ** 5)).toBe("5.00 PiB");
  });

  it("负数和非有限值显示破折号", () => {
    expect(formatBytes(-1)).toBe("—");
    expect(formatBytes(Number.NaN)).toBe("—");
    expect(formatBytes(Number.POSITIVE_INFINITY)).toBe("—");
  });
});

describe("formatHertz", () => {
  it("按量级选单位", () => {
    expect(formatHertz(3_800_000_000)).toBe("3.80 GHz");
    expect(formatHertz(2_400_000_005)).toBe("2.40 GHz");
    expect(formatHertz(100_000_000)).toBe("100 MHz");
    expect(formatHertz(1000)).toBe("1000 Hz");
  });

  it("非法值显示破折号", () => {
    expect(formatHertz(-5)).toBe("—");
  });
});

describe("formatValue", () => {
  it("按单位加后缀", () => {
    expect(formatValue(42.5, "celsius", "en")).toBe("42.5 °C");
    expect(formatValue(65, "watt", "en")).toBe("65 W");
    expect(formatValue(1.25, "volt", "en")).toBe("1.250 V");
    expect(formatValue(45.5, "percent", "en")).toBe("45.5 %");
    expect(formatValue(16, "none", "en")).toBe("16");
    expect(formatValue(3.14159, "none", "en")).toBe("3.14");
  });

  it("容量小的用 mWh，大的换成 Wh", () => {
    expect(formatValue(4500, "milliwattHour", "en")).toBe("4.5 Wh");
    expect(formatValue(450, "milliwattHour", "en")).toBe("450 mWh");
  });

  it("内存速率按 MT/s 显示，不加千位分隔", () => {
    expect(formatValue(5_600_000_000, "transferPerSecond", "en")).toBe("5600 MT/s");
    expect(formatValue(12_000_000_000, "transferPerSecond", "zh-CN")).toBe("12000 MT/s");
  });

  it("电压以毫伏计时，上到一伏之后换成 V", () => {
    expect(formatValue(1100, "millivolt", "en")).toBe("1.1 V");
    expect(formatValue(1350, "millivolt", "en")).toBe("1.35 V");
    expect(formatValue(750, "millivolt", "en")).toBe("750 mV");
  });

  it("数组值用斜杠连起来（内存时序）", () => {
    expect(formatValue([16, 18, 18, 36], "none", "en")).toBe("16 / 18 / 18 / 36");
  });

  it("大数字按语言加千位分隔", () => {
    expect(formatValue(45000, "milliwattHour", "en")).toBe("45 Wh");
    expect(formatValue(86400, "second", "en")).toBe("86,400 s");
    expect(formatValue(86400, "second", "zh-CN")).toBe("86,400 s");
  });
});

describe("formatField", () => {
  it("有值就格式化", () => {
    expect(
      formatField(
        { value: 34_359_738_368, unit: "byte", source: "windowsApi", confidence: "exact", error: null, privilege: "user", sensitive: false },
        "en",
      ),
    ).toBe("32.00 GiB");
  });

  it("没值时是空字符串，由界面负责显示降级态", () => {
    expect(
      formatField(
        { value: null, unit: "byte", source: "windowsApi", confidence: "exact", error: "unavailable", privilege: "user", sensitive: false },
        "en",
      ),
    ).toBe("");
  });
});

describe("formatNumber / formatTime", () => {
  it("最多保留两位小数，并按语言加千位分隔", () => {
    expect(formatNumber(1234567.891, "en")).toBe("1,234,567.89");
    expect(formatNumber(8, "en")).toBe("8");
  });

  it("时间是当地的时分秒（英文按 12 小时制带上午 / 下午）", () => {
    expect(formatTime(1_733_000_000_000, "en")).toMatch(/^\d{2}:\d{2}:\d{2} (AM|PM)$/);
    expect(formatTime(1_733_000_000_000, "zh-CN")).toMatch(/^\d{2}:\d{2}:\d{2}$/);
  });
});
