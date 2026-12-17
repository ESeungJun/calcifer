// 맥북 화면을 쓰지 않고 Calcifer 화면을 찍는다(#125).
// Calcifer 화면 코드를 맥 앱 창과 같은 엔진(WebKit)으로 화면 밖에서 그리고, Tauri 명령은 scenes.mjs 의 자료로 답한다.
// 웹 지원을 더하는 것이 아니라 확인용 그리기만 한다. OS 창(알림·저장 창)과 엔진 동작은 여기서 보지 않는다.
//   pnpm shots [장면 이름 일부] [--out 폴더]   기본 폴더: .work/shots/<날짜-시각>
import { createServer } from "vite";
import { webkit } from "playwright";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { scenes, defaults, dataFor } from "./scenes.mjs";

const args = process.argv.slice(2);
const outAt = args.indexOf("--out");
const out = outAt >= 0 ? args[outAt + 1] : join(".work/shots", new Date().toISOString().slice(0, 16).replace(/[:T]/g, "-"));
// --out 다음 칸(폴더)은 장면 이름으로 보지 않는다
const pick = args.find((a, i) => !a.startsWith("--") && !(outAt >= 0 && i === outAt + 1));
const sizes = [
  [890, 600],
  [1280, 800],
  [1600, 1000],
];

// 브라우저 안에서 돈다: Tauri 내부 객체를 흉내 내 invoke 를 자료로 답한다.
function fakeTauri({ data, defaults }) {
  const callbacks = new Map();
  let next = 1;
  const unknown = [];
  window.__CALCIFER_UNKNOWN__ = unknown;
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    transformCallback(cb, once) {
      const id = next++;
      callbacks.set(id, (v) => {
        if (once) callbacks.delete(id);
        return cb && cb(v);
      });
      return id;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    convertFileSrc: (p) => p,
    async invoke(cmd, args) {
      if (cmd.startsWith("plugin:event|")) return cmd.endsWith("listen") ? next++ : null;
      if (cmd === "list") return data.list;
      if (cmd === "conversation") return data.conversations[args.id] ?? Promise.reject("대화를 찾지 못했어요.");
      if (cmd === "prefs") return data.prefs;
      if (cmd === "search") return data.search;
      // 인자에 따라 답이 다른 명령: { $by: "인자 이름", map: { 값: 답 }, else: 답 } (계정별 로그인 상태 등, 이슈 252)
      if (cmd in defaults) {
        // 고른 답이 다시 { $by } 면 한 번 더 고른다(서비스별 → 계정별, 이슈 324)
        let v = defaults[cmd];
        while (v && typeof v === "object" && "$by" in v) v = v.map[args?.[v.$by] ?? ""] ?? v.else;
        return v;
      }
      if (!/^(set_|save_|memory_|link_|ext_)/.test(cmd)) unknown.push(cmd);
      return null;
    },
  };
}

const server = await createServer({ logLevel: "error", server: { port: 0, strictPort: false } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await webkit.launch();
mkdirSync(out, { recursive: true });
let count = 0;
try {
  for (const scene of scenes.filter((s) => !pick || s.name.includes(pick))) {
    for (const [w, h] of sizes) {
      // 처음 켠 장면은 컴퓨터 언어를 따르므로 한국어로 고정한다(영어 장면은 prefs.lang 으로, 이슈 246)
      const page = await browser.newPage({
        locale: "ko-KR",
        viewport: { width: w, height: h },
        deviceScaleFactor: 2,
        colorScheme: scene.prefs?.theme === "dark" ? "dark" : "light",
      });
      // 화면이 그려지다 깨지면 캡처만 보고는 까닭을 모른다. 오류 글을 같이 남긴다
      page.on("pageerror", (e) => console.log(`  (화면 오류: ${e.message})`));
      await page.addInitScript(fakeTauri, { data: dataFor(scene), defaults: { ...defaults, ...(scene.mocks ?? {}) } });
      await page.goto(url);
      await page.waitForFunction(() => document.querySelector("main, .app, #app > *"));
      await page.waitForTimeout(400);
      if (scene.act) await scene.act(page);
      const file = join(out, `${scene.name}_${w}x${h}.png`);
      await page.screenshot({ path: file });
      const unknown = await page.evaluate(() => window.__CALCIFER_UNKNOWN__);
      if (unknown.length) console.log(`  (모르는 명령: ${[...new Set(unknown)].join(", ")})`);
      console.log(file);
      count++;
      await page.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}
console.log(`장면 ${count}장을 찍었어요: ${out}`);
