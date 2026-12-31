import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { Confidence, FieldError, FieldValue, Unit } from "../../lib/hal/types";
import { FieldView } from "./FieldView";

function field(overrides: Partial<FieldValue<unknown>> = {}): FieldValue<unknown> {
  return {
    value: "Windows 11 Pro",
    unit: "none",
    source: "registry",
    confidence: "exact",
    error: null,
    privilege: "user",
    sensitive: false,
    ...overrides,
  };
}

function missing(error: FieldError, confidence: Confidence = "exact"): FieldValue<unknown> {
  return field({ value: null, error, confidence });
}

describe("FieldView：有值", () => {
  it("显示格式化后的值", () => {
    render(<FieldView field={field({ value: 34_359_738_368, unit: "byte" })} />);
    expect(screen.getByText("32.00 GiB")).toBeInTheDocument();
  });

  it("数组值用斜杠连接", () => {
    render(<FieldView field={field({ value: [16, 18, 18, 36] })} />);
    expect(screen.getByText("16 / 18 / 18 / 36")).toBeInTheDocument();
  });

  it("估算值带「估算值」标注", () => {
    render(<FieldView field={field({ confidence: "estimated" })} />);
    expect(screen.getByText("估算值")).toBeInTheDocument();
  });

  it("未识别的原始标识带「未识别」标注", () => {
    render(<FieldView field={field({ value: "RISCV64", confidence: "unknown" })} />);
    expect(screen.getByText("RISCV64")).toBeInTheDocument();
    expect(screen.getByText("未识别")).toBeInTheDocument();
  });

  it("可信度是精确或推导时不加标注", () => {
    const { container } = render(<FieldView field={field({ confidence: "derived" })} />);
    expect(container.querySelector("span.rounded-full")).not.toBeInTheDocument();
  });

  it("敏感字段带说明图标", () => {
    render(<FieldView field={field({ sensitive: true })} />);
    expect(screen.getByRole("img", { name: "敏感信息，导出时默认隐藏" })).toBeInTheDocument();
  });

  it("布尔值显示成「是 / 否」", () => {
    const { unmount } = render(<FieldView field={field({ value: true })} />);
    expect(screen.getByText("是")).toBeInTheDocument();
    unmount();
    render(<FieldView field={field({ value: false })} />);
    expect(screen.getByText("否")).toBeInTheDocument();
  });

  it("枚举值按字段显示成文案，可信度标注照常", () => {
    render(
      <FieldView
        field={field({ value: "dual", confidence: "estimated" })}
        fieldId="memory.channel_mode"
      />,
    );
    expect(screen.getByText("双通道")).toBeInTheDocument();
    expect(screen.getByText("估算值")).toBeInTheDocument();
  });

  it("不知道字段是哪个枚举时，枚举值按原始取值显示", () => {
    render(<FieldView field={field({ value: "dual" })} />);
    expect(screen.getByText("dual")).toBeInTheDocument();
  });

  it("文案还没跟上的枚举取值显示原始取值，不显示文案键", () => {
    render(<FieldView field={field({ value: "ddr6" })} fieldId="memory.memory_type" />);
    expect(screen.getByText("ddr6")).toBeInTheDocument();
  });
});

describe("FieldView：没值", () => {
  it("不可用：显示原因、说明和重试按钮", async () => {
    const onRetry = vi.fn();
    render(<FieldView field={missing("unavailable")} onRetry={onRetry} />);

    expect(screen.getByText("不可用")).toBeInTheDocument();
    expect(screen.getByText("读取没有成功，可以重试。")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(onRetry).toHaveBeenCalledOnce();
  });

  it("不可用且正在重试：按钮禁用", () => {
    render(<FieldView field={missing("unavailable")} onRetry={() => undefined} retrying />);
    expect(screen.getByRole("button", { name: "重试" })).toBeDisabled();
  });

  it("权限不足：锁图标加说明，没有重试入口", () => {
    const { container } = render(
      <FieldView field={missing("permissionDenied", "exact")} onRetry={() => undefined} />,
    );
    expect(screen.getByText("需要管理员权限")).toBeInTheDocument();
    expect(screen.getByText("以管理员身份重启后才能读取。")).toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
    // 锁图标（lucide 的 Lock）。
    expect(container.querySelector("svg.lucide-lock")).toBeInTheDocument();
  });

  it.each<[FieldError, string, string]>([
    ["notImplemented", "当前版本暂不支持", "需要后续版本提供驱动支持。"],
    ["notSupported", "这台电脑不支持", "这台电脑的硬件或系统没有提供这一项。"],
    ["unknown", "无法识别", "固件或系统没有给出有效的值，或者规格库里还没有收录这一项。"],
  ])("%s：显示原因和说明，没有重试入口", (error, label, hint) => {
    render(<FieldView field={missing(error, "unknown")} onRetry={() => undefined} />);
    expect(screen.getByText(label)).toBeInTheDocument();
    expect(screen.getByText(hint)).toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("没值也没有原因（违反契约）：只显示占位符", () => {
    render(<FieldView field={field({ value: null, error: null })} />);
    expect(screen.getByText("—")).toBeInTheDocument();
  });
});

describe("单位", () => {
  it.each<[Unit, number, string]>([
    ["celsius", 42.5, "42.5 °C"],
    ["watt", 65, "65 W"],
    ["percent", 45.5, "45.5 %"],
    ["hertz", 3_800_000_000, "3.80 GHz"],
    ["transferPerSecond", 5_600_000_000, "5600 MT/s"],
    ["millivolt", 1100, "1.1 V"],
  ])("%s 按单位显示", (unit, value, text) => {
    render(<FieldView field={field({ value, unit })} />);
    expect(screen.getByText(text)).toBeInTheDocument();
  });
});
