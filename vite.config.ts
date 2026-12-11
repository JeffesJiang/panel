import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// 通过移动端开发时，Tauri CLI 会设置这个变量；桌面开发不需要。
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react(), tailwindcss()],

  // 不要清屏，免得盖住 Rust 侧的编译错误。
  clearScreen: false,

  server: {
    // Tauri 配置里写死了这个端口，被占用时直接报错，而不是换端口。
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: {
      // Rust 侧的改动由 Tauri CLI 负责触发重编译。
      ignored: ["**/src-tauri/**"],
    },
  },

  build: {
    // 目标和压缩器都用 Vite 的默认值：WebView2 是常青的 Chromium，不需要降级语法；
    // Vite 8 默认用 Oxc，指定 esbuild 反而要另外装一个依赖。
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },

  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
    restoreMocks: true,
  },
});
