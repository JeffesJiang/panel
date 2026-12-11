import {
  BatteryCharging,
  CircuitBoard,
  Cpu,
  Gpu,
  HardDrive,
  Keyboard,
  Layers,
  LayoutDashboard,
  MemoryStick,
  Monitor,
  Network,
  Settings,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";

import type { ModuleId } from "./lib/hal/types";

export type PageId =
  | "summary"
  | "motherboard"
  | "cpu"
  | "memory"
  | "gpu"
  | "display"
  | "storage"
  | "network"
  | "power"
  | "os"
  | "peripherals"
  | "settings";

/** 页面按哪一期交付（需求文档 §6）。 */
export type Milestone = "M2" | "M3";

type PageGroup = "root" | "hardware" | "system";

export interface PageDefinition {
  readonly id: PageId;
  readonly icon: LucideIcon;
  readonly group: PageGroup;
  /** 这一页对应的硬件模块；`null` 表示它不是硬件模块页。 */
  readonly module: ModuleId | null;
  /** 还没交付的页面计划在哪一期交付；`null` 表示现在就能用。 */
  readonly milestone: Milestone | null;
}

/**
 * 导航表。数组顺序就是侧栏顺序。
 *
 * 已打通的模块：CPU / 内存 / OS（M1，用来验证整条数据链路），显卡与主板（M2）。其余页面先占位。
 */
export const PAGES: readonly PageDefinition[] = [
  { id: "summary", icon: LayoutDashboard, group: "root", module: null, milestone: null },
  { id: "motherboard", icon: CircuitBoard, group: "hardware", module: "motherboard", milestone: null },
  { id: "cpu", icon: Cpu, group: "hardware", module: "cpu", milestone: null },
  { id: "memory", icon: MemoryStick, group: "hardware", module: "memory", milestone: null },
  { id: "gpu", icon: Gpu, group: "hardware", module: "gpu", milestone: null },
  { id: "display", icon: Monitor, group: "hardware", module: null, milestone: "M3" },
  { id: "storage", icon: HardDrive, group: "hardware", module: null, milestone: "M3" },
  { id: "network", icon: Network, group: "hardware", module: null, milestone: "M3" },
  { id: "power", icon: BatteryCharging, group: "hardware", module: null, milestone: "M3" },
  { id: "peripherals", icon: Keyboard, group: "hardware", module: null, milestone: "M3" },
  { id: "os", icon: Layers, group: "system", module: "os", milestone: null },
  { id: "settings", icon: Settings, group: "root", module: null, milestone: null },
];

const PAGE_BY_ID = new Map(PAGES.map((page) => [page.id, page]));

export function isPageId(value: string): value is PageId {
  return PAGES.some((page) => page.id === value);
}

export function pageDefinition(page: PageId): PageDefinition {
  const definition = PAGE_BY_ID.get(page);
  // `page` 的类型保证了查得到；真查不到，说明导航表和 `PageId` 对不上，是编程错误。
  if (!definition) {
    throw new Error(`Page "${page}" is missing from PAGES`);
  }
  return definition;
}
