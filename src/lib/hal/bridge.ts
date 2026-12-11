import { invoke, isTauri } from "@tauri-apps/api/core";

import type { ModuleId, ModuleSnapshot, ProviderError } from "./types";

/** 数据从哪里来。 */
export type Backend = "tauri" | "browser-mock";

export function detectBackend(): Backend {
  return isTauri() ? "tauri" : "browser-mock";
}

/**
 * 扫描一个模块。
 *
 * 只有在浏览器里开发界面时才用演示数据；Tauri 应用内一律调用 Rust 侧。
 * `import.meta.env.DEV` 在生产构建里恒为 false，所以演示数据不会被打进安装包。
 */
export async function fetchModule<M extends ModuleId>(module: M): Promise<ModuleSnapshot<M>> {
  if (import.meta.env.DEV && !isTauri()) {
    const { mockSnapshot } = await import("./mock");
    return mockSnapshot(module);
  }
  return invoke<ModuleSnapshot<M>>("get_module", { module });
}

export interface ProviderInfo {
  /** 例如 `windows`、`mock`。 */
  name: string;
  platform: string | null;
}

export function fetchProviderInfo(): Promise<ProviderInfo> {
  return invoke<ProviderInfo>("provider_info");
}

/** Tauri 把 Rust 侧的错误原样传回来；其他情况（比如网络层、序列化）拿到的是字符串。 */
export function toErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  const providerError = error as Partial<ProviderError> | null;
  if (providerError && typeof providerError.message === "string") {
    return providerError.message;
  }
  return String(error);
}
