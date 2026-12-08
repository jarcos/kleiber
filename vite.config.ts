import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  build: {
    // ES2021 supports logical assignment (`||=`) natively (Safari 14+ / macOS 11+),
    // avoiding esbuild's broken ES2020 lowering inside @xterm/xterm's DECRQM handler.
    target: "es2021",
  },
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
      ignored: ["**/src-tauri/**", "**/coverage/**"],
    },
  },
});
