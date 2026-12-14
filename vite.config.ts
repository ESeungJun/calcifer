import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// 화면 코드는 ui/, 빌드 결과는 ui-dist/(tauri.conf.json frontendDist).
// Tauri 는 고정 포트를 기대하므로 포트가 차 있으면 실패하게 둔다.
export default defineConfig({
  root: "ui",
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: "127.0.0.1", watch: { ignored: ["**/src-tauri/**", "**/target/**"] } },
  build: { outDir: "../ui-dist", emptyOutDir: true },
  test: { environment: "jsdom", include: ["src/**/*.test.ts"] },
  resolve: process.env.VITEST ? { conditions: ["browser"] } : undefined,
});
