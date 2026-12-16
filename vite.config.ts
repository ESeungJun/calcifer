import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import process from "node:process";

// 화면 코드는 ui/, 빌드 결과는 ui-dist/(tauri.conf.json frontendDist).
// root 가 ui/ 라서 Svelte 설정 파일 위치를 직접 알려 준다(svelte-check 와 같은 설정을 쓰게).
// Tauri 는 고정 포트를 기대하므로 포트가 차 있으면 실패하게 둔다.
export default defineConfig({
  root: "ui",
  plugins: [svelte({ configFile: "../svelte.config.js" })],
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: "127.0.0.1", watch: { ignored: ["**/src-tauri/**", "**/target/**"] } },
  build: { outDir: "../ui-dist", emptyOutDir: true },
  test: { environment: "jsdom", include: ["src/**/*.test.ts"], setupFiles: ["src/test-setup.ts"] },
  resolve: process.env.VITEST ? { conditions: ["browser"] } : undefined,
});
