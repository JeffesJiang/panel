import { useCallback, useSyncExternalStore } from "react";

/** 订阅一个媒体查询，返回它当前成不成立。 */
export function useMediaQuery(query: string): boolean {
  const subscribe = useCallback(
    (onStoreChange: () => void) => {
      const media = window.matchMedia(query);
      media.addEventListener("change", onStoreChange);
      return () => media.removeEventListener("change", onStoreChange);
    },
    [query],
  );
  return useSyncExternalStore(
    subscribe,
    () => window.matchMedia(query).matches,
    // 服务端渲染用不到，但接口要求给出首次渲染前的值。
    () => false,
  );
}
