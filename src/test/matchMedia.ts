import { vi } from "vitest";

function createMediaQueryList(query: string, matches: boolean): MediaQueryList {
  return {
    matches,
    media: query,
    onchange: null,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
    addListener: () => undefined,
    removeListener: () => undefined,
    dispatchEvent: () => false,
  };
}

/**
 * jsdom 没有实现 `matchMedia`，而主题和紧凑布局都要用它。
 * 装一个替身：默认所有查询都不成立（浅色、够宽）。
 */
export function installMatchMediaMock(): void {
  Object.defineProperty(window, "matchMedia", {
    writable: true,
    value: vi.fn((query: string) => createMediaQueryList(query, false)),
  });
}

/** 让媒体查询按 `matches` 回答。 */
export function mockMediaQueries(matches: (query: string) => boolean): void {
  vi.mocked(window.matchMedia).mockImplementation((query) => createMediaQueryList(query, matches(query)));
}
