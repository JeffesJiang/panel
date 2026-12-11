import { getVersion } from "@tauri-apps/api/app";
import { useQuery } from "@tanstack/react-query";

import { detectBackend } from "../lib/hal/bridge";

/** 应用版本号（读自 Tauri 配置）。浏览器里跑界面时没有，返回 `undefined`。 */
export function useAppVersion(): string | undefined {
  const inApp = detectBackend() === "tauri";
  const query = useQuery({
    queryKey: ["app-version"],
    queryFn: () => getVersion(),
    enabled: inApp,
    staleTime: Number.POSITIVE_INFINITY,
  });
  return inApp ? query.data : undefined;
}
