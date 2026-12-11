import { useEffect, useState } from "react";

import { isPageId, type PageId } from "../navigation";

/** 从地址的 hash 里读出当前页面，例如 `#/cpu` → `"cpu"`。读不出来就回到摘要页。 */
export function readHashRoute(): PageId {
  const page = window.location.hash.replace(/^#\/?/, "");
  return isPageId(page) ? page : "summary";
}

/**
 * 用 hash 当路由：应用里不需要 History 接口的权限，地址里带个页面名也方便直接跳转。
 * 导航本身用普通的 `<a href="#/…">`，这里只负责跟踪当前是哪一页。
 */
export function useHashRoute(): PageId {
  const [page, setPage] = useState<PageId>(readHashRoute);

  useEffect(() => {
    const onHashChange = () => setPage(readHashRoute());
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  return page;
}
