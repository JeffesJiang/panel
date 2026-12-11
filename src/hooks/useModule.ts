import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useMemo } from "react";

import { detectBackend, fetchModule, fetchProviderInfo } from "../lib/hal/bridge";
import type { ModuleId } from "../lib/hal/types";

/** 模块查询共用的键前缀；「刷新全部」时按它统一失效。 */
const MODULE_KEY = ["module"] as const;

/**
 * 读取一个模块。
 *
 * 结果带缓存：同一个页面里多处用到时只读一次，切回刚看过的页面也不用干等（NFR-2）。
 */
export function useModule<M extends ModuleId>(module: M) {
  const queryClient = useQueryClient();
  const queryKey = useMemo(() => [...MODULE_KEY, module] as const, [module]);

  const query = useQuery({
    queryKey,
    queryFn: () => fetchModule(module),
    staleTime: 30_000,
    retry: 1,
  });

  /** 让这个模块的缓存失效并重新读取。 */
  const refresh = useCallback(() => {
    void queryClient.invalidateQueries({ queryKey });
  }, [queryClient, queryKey]);

  return { query, refresh };
}

/** 让所有模块的缓存失效并重新读取（FR-11-3 的手动全量刷新）。 */
export function useRefreshAll(): () => void {
  const queryClient = useQueryClient();
  return useCallback(() => {
    void queryClient.invalidateQueries({ queryKey: MODULE_KEY });
  }, [queryClient]);
}

/**
 * 数据来源的名字：`windows`、`mock`，或者浏览器里跑界面时的 `browser-mock`。
 * 应用里还没读到（或者读失败）时是 `null`。
 */
export function useProviderName(): string | null {
  const inApp = detectBackend() === "tauri";
  const query = useQuery({
    queryKey: ["provider-info"],
    queryFn: fetchProviderInfo,
    enabled: inApp,
    staleTime: Number.POSITIVE_INFINITY,
    select: (info) => info.name,
  });
  return inApp ? (query.data ?? null) : "browser-mock";
}
