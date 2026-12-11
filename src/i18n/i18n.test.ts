import { describe, expect, it } from "vitest";

import i18n from "./index";
import { en } from "./en";
import { zhCN } from "./zh-CN";

function leafKeys(object: object, prefix = ""): string[] {
  return Object.entries(object).flatMap(([key, value]) =>
    typeof value === "string" ? [`${prefix}${key}`] : leafKeys(value, `${prefix}${key}.`),
  );
}

describe("文案资源", () => {
  it("中英文的键完全一致", () => {
    expect(leafKeys(en).sort()).toEqual(leafKeys(zhCN).sort());
  });

  it.each(["zh-CN", "en"])("%s 的每条文案都翻了", (lng) => {
    for (const key of leafKeys(zhCN)) {
      const text = String(i18n.t(key, { lng }));
      expect(text, key).not.toBe(key);
      expect(text.trim(), key).not.toBe("");
    }
  });

  it("带占位符的文案能正确插值", () => {
    expect(i18n.t("summary.cores", { lng: "zh-CN", physical: 8, logical: 16 })).toBe(
      "8 核 / 16 线程",
    );
    expect(i18n.t("summary.cores", { lng: "en", physical: 8, logical: 16 })).toBe(
      "8 cores / 16 threads",
    );
  });
});
