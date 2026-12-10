import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import process from "node:process";

const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [vue()],

  // Tauri 开发专用配置：
  // 1. 不清屏，避免遮住 Rust 的编译错误
  clearScreen: false,
  // 2. tauri 需要固定端口，端口被占用时直接失败
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. 忽略 src-tauri 目录
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    // 桌面应用：牺牲一点体积换更小的分包碎片
    target: "es2022",
    sourcemap: false,
  },
}));
