// 맥북 화면을 쓰지 않고 Calcifer 화면을 찍는다(#125).
// Calcifer 화면 코드를 맥 앱 창과 같은 엔진(WebKit)으로 화면 밖에서 그리고, Tauri 명령은 scenes.mjs 의 자료로 답한다.
// 웹 지원을 더하는 것이 아니라 확인용 그리기만 한다. OS 창(알림·저장 창)과 엔진 동작은 여기서 보지 않는다.
//   pnpm shots [장면 이름 일부] [--out 폴더]   기본 폴더: .work/shots/<날짜-시각>
//   --css 파일: 그 CSS 를 화면 위에 덧입혀 찍는다(디자인 시안 비교, 이슈 431)
import { createServer } from "vite";
import { chromium, webkit } from "playwright";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { scenes, defaults, dataFor } from "./scenes.mjs";

const args = process.argv.slice(2);
const outAt = args.indexOf("--out");
const out = outAt >= 0 ? args[outAt + 1] : join(".work/shots", new Date().toISOString().slice(0, 16).replace(/[:T]/g, "-"));
const sizeAt = args.indexOf("--size");
const cssAt = args.indexOf("--css");
const css = cssAt >= 0 ? args[cssAt + 1] : null;
if (cssAt >= 0 && (!css || css.startsWith("--"))) throw new Error("--css 다음에 덧입힐 CSS 파일 경로를 적어 주세요");
// --out·--size·--css 다음 칸(값)은 장면 이름으로 보지 않는다
const valueAt = new Set([outAt, sizeAt, cssAt].filter((i) => i >= 0).map((i) => i + 1));
const pick = args.find((a, i) => !a.startsWith("--") && !valueAt.has(i));
// --size 2200x1200: 그 크기 하나만 찍는다(큰 모니터 확인, 이슈 389)
const one = sizeAt >= 0 ? /^(\d+)x(\d+)$/.exec(args[sizeAt + 1] ?? "") : null;
if (sizeAt >= 0 && !one) throw new Error("--size 는 2200x1200 꼴로 적어 주세요");
const sizes = one
  ? [[Number(one[1]), Number(one[2])]]
  : [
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
        if (v?.$never) return new Promise(() => {}); // 끝나지 않는 명령: '보내는 중' 같은 화면을 찍을 때(이슈 481)
        return v;
      }
      if (!/^(set_|save_|memory_|link_|ext_)/.test(cmd)) unknown.push(cmd);
      return null;
    },
  };
}

// --align: 캡처 대신 아이콘과 옆 글자의 세로 가운데가 어긋난 곳을 수치로 찾는다(이슈 303).
// 가로로 늘어놓은 줄(flex row)에서 작은 아이콘(24px 이하)의 가운데와, 옆 칸 첫 글자 줄의 가운데를 잰다.
const align = args.includes("--align");
const found = new Map();
function measureAlign() {
  const res = [];
  const path = (el) => {
    const parts = [];
    for (let e = el; e && e !== document.body && parts.length < 3; e = e.parentElement) {
      parts.unshift(e.tagName.toLowerCase() + (typeof e.className === "string" && e.className ? "." + e.className.trim().split(/\s+/).filter((c) => !c.startsWith("s-") && !c.startsWith("svelte-")).join(".") : ""));
    }
    return parts.join(" > ");
  };
  const firstLine = (el) => {
    const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      if (!n.textContent.trim()) continue;
      const r = document.createRange();
      r.selectNodeContents(n);
      const rect = [...r.getClientRects()].find((x) => x.width > 0 && x.height > 0);
      if (rect) return rect;
    }
    return null;
  };
  const isIcon = (el) => {
    const r = el.getBoundingClientRect();
    if (!r.width || r.width > 24 || r.height > 24) return false;
    if (el.tagName.toLowerCase() === "svg") return true;
    return !el.textContent.trim() && !!el.querySelector("svg");
  };
  for (const box of document.querySelectorAll("body *")) {
    const cs = getComputedStyle(box);
    if (!cs.display.includes("flex") || cs.flexDirection.startsWith("column")) continue;
    const kids = [...box.children].filter((k) => { const r = k.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(k).position !== "absolute"; });
    const icons = kids.filter(isIcon);
    if (!icons.length) continue;
    const holder = kids.find((k) => !isIcon(k) && firstLine(k));
    const text = holder && firstLine(holder);
    if (!text) continue;
    const br = box.getBoundingClientRect();
    if (text.top >= br.bottom || text.bottom <= br.top) continue; // 잘려서 안 보이는 글(폭이 모자라 숨긴 모델 이름)
    const tc = text.top + text.height / 2;
    const hr = holder.getBoundingClientRect();
    for (const ic of icons) {
      const r = ic.getBoundingClientRect();
      const d = Math.round((r.top + r.height / 2 - tc) * 10) / 10;
      // 제목·설명 두 줄 묶음 옆 아이콘은 묶음 가운데에 두는 것이 의도다
      if (hr.height > text.height * 1.6 && Math.abs(r.top + r.height / 2 - (hr.top + hr.height / 2)) <= 0.5) continue;
      if (Math.abs(d) > 0.5) res.push({ where: path(box), icon: path(ic).split(" > ").pop(), diff: d });
    }
  }
  // 오른쪽 패널 단추 줄(이슈 442): 옆 단추를 1px 넘게 덮으면 다른 단추가 눌린다
  const bar = [...document.querySelectorAll(".rp .bar .vb, .rp .bar .mb")];
  bar.forEach((b, i) => {
    const over = i ? Math.round(bar[i - 1].getBoundingClientRect().right - b.getBoundingClientRect().left) : 0;
    if (over > 1) res.push({ where: path(b), icon: "(옆 단추와 겹침)", diff: over });
  });
  // 옆 칸의 첫 줄과 가운데를 맞춰야 하는 큰 아이콘(24px 넘음, 위 검사가 건너뜀, 이슈 376): [아이콘, 그 옆 첫 줄]
  // 아이콘 칸(.avatar)은 열 높이로 늘어나므로 그 안의 아이콘 자체(.ic)를 잰다
  for (const [box, iconSel, lineSel] of [[".ai", ".avatar .ic", ".ai > .col > .running:first-child"]]) {
    for (const line of document.querySelectorAll(lineSel)) {
      const ic = line.closest(box)?.querySelector(iconSel);
      if (!ic) continue;
      const a = ic.getBoundingClientRect(), r = line.getBoundingClientRect();
      const d = Math.round((a.top + a.height / 2 - (r.top + r.height / 2)) * 10) / 10;
      if (Math.abs(d) > 0.5) res.push({ where: path(line), icon: path(ic).split(" > ").pop(), diff: d });
    }
  }
  // 한 줄에 놓인 것들의 '보이는' 가운데(이슈 303): 글자는 줄 상자가 아니라 실제 획(잉크)의 가운데를 잰다.
  // 숫자·한글·줄표는 줄 상자 가운데가 같아도 획의 가운데가 달라 어긋나 보인다. 아이콘은 상자 가운데.
  const cv = document.createElement("canvas").getContext("2d");
  const ink = (el) => {
    const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      const t = n.textContent.trim();
      if (!t) continue;
      const r = document.createRange();
      r.selectNodeContents(n);
      const rect = [...r.getClientRects()].find((x) => x.width > 0 && x.height > 0);
      if (!rect) continue;
      const c = getComputedStyle(n.parentElement);
      cv.font = `${c.fontStyle} ${c.fontWeight} ${c.fontSize} ${c.fontFamily}`;
      const m = cv.measureText(t);
      const base = rect.top + (rect.height - (m.fontBoundingBoxAscent + m.fontBoundingBoxDescent)) / 2 + m.fontBoundingBoxAscent;
      return { y: base - (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2, t: t.slice(0, 8) };
    }
    return null;
  };
  for (const box of document.querySelectorAll("body *")) {
    const cs = getComputedStyle(box);
    if (!cs.display.includes("flex") || cs.flexDirection.startsWith("column") || cs.flexWrap !== "nowrap") continue;
    const br = box.getBoundingClientRect();
    if (!br.height || br.height > 44) continue; // 한 줄짜리 줄만
    const parts = [];
    const walk = (el) => {
      for (const k of el.children) {
        const r = k.getBoundingClientRect();
        if (!r.width || !r.height || getComputedStyle(k).position === "absolute") continue;
        if (isIcon(k)) parts.push({ y: r.top + r.height / 2, t: "[아이콘]" });
        else if (getComputedStyle(k).display.includes("flex") && !getComputedStyle(k).flexDirection.startsWith("column")) walk(k);
        else if (r.height <= 30) { const i = ink(k); if (i && i.y > br.top && i.y < br.bottom) parts.push(i); } // 잘려 안 보이는 글은 뺀다
      }
    };
    walk(box);
    if (parts.length < 2 || !parts.some((p) => p.t === "[아이콘]")) continue;
    const mid = br.top + br.height / 2;
    const off = parts.map((p) => Math.round((p.y - mid) * 10) / 10);
    if (Math.max(...off) - Math.min(...off) > 1.5) res.push({ where: path(box) + " (보이는 가운데)", icon: parts.map((p, i) => `${p.t}${off[i] > 0 ? "+" : ""}${off[i]}`).join(" "), diff: Math.round((Math.max(...off) - Math.min(...off)) * 10) / 10 });
  }
  // 글 줄 안에 섞인 아이콘(부모가 flex 가 아님): 같은 부모의 첫 글자 줄과 잰다
  for (const ic of document.querySelectorAll("body svg, body .ico, body .ic")) {
    const box = ic.parentElement;
    if (!box || !isIcon(ic) || getComputedStyle(box).display.includes("flex") || getComputedStyle(box).display.includes("grid")) continue;
    const own = [...box.childNodes].filter((n) => n !== ic && !(n.nodeType === 1 && isIcon(n)));
    let text = null;
    for (const n of own) {
      if (n.nodeType === 3 && n.textContent.trim()) { const r = document.createRange(); r.selectNodeContents(n); text = [...r.getClientRects()].find((x) => x.width > 0); }
      else if (n.nodeType === 1) text = firstLine(n);
      if (text) break;
    }
    if (!text) continue;
    const r = ic.getBoundingClientRect();
    if (Math.abs(r.top - text.top) > 20) continue; // 다른 줄
    const d = Math.round((r.top + r.height / 2 - (text.top + text.height / 2)) * 10) / 10;
    if (Math.abs(d) > 0.5) res.push({ where: path(box) + " (글 줄 안)", icon: path(ic).split(" > ").pop(), diff: d });
  }
  return res;
}

const server = await createServer({ logLevel: "error", server: { port: 0, strictPort: false } });
await server.listen();
const url = server.resolvedUrls.local[0];
// 맥 화면이 잠겨 있으면 WebKit 에는 누르기가 전달되지 않는다. 그때는 SHOTS_BROWSER=chrome 으로 깔려 있는 Chrome 을 창 없이 띄워 누르는 장면을 확인한다(글자 모양은 앱과 조금 다름)
const browser = await (process.env.SHOTS_BROWSER === "chrome" ? chromium.launch({ channel: "chrome" }) : webkit.launch());
mkdirSync(out, { recursive: true });
let count = 0;
const broken = [];
try {
  const queue = scenes.filter((s) => !pick || s.name.includes(pick));
  // 장면마다 따로 연 페이지라 서로 영향이 없어 함께 돌리고, 깨진 장면은 모아서 끝에 알린다(이슈 483: 한 장면씩이면 전체에 10분)
  const run = async (scene) => {
    for (const [w, h] of align ? [sizes[0]] : sizes) {
      scene.at = `${w}x${h}`; // 깨졌을 때 어느 크기였는지
      // 처음 켠 장면은 컴퓨터 언어를 따르므로 한국어로 고정한다(영어 장면은 prefs.lang 으로, 이슈 246)
      const page = await browser.newPage({
        locale: "ko-KR",
        viewport: { width: w, height: h },
        deviceScaleFactor: 2,
        colorScheme: scene.prefs?.theme === "dark" ? "dark" : "light",
      });
      // 화면이 그려지다 깨지면 캡처만 보고는 까닭을 모른다. 오류 글을 같이 남긴다
      page.on("pageerror", (e) => console.log(`  (화면 오류, ${scene.name} ${w}x${h}: ${e.message})`));
      await page.addInitScript(fakeTauri, { data: dataFor(scene), defaults: { ...defaults, ...(scene.mocks ?? {}) } });
      await page.goto(url);
      await page.waitForFunction(() => document.querySelector("main, .app, #app > *"));
      if (css) await page.addStyleTag({ path: css });
      await page.waitForTimeout(400);
      if (align) page.setDefaultTimeout(8000);
      if (scene.act) await scene.act(page);
      if (align) {
        for (const m of await page.evaluate(measureAlign)) {
          const key = `${m.where} | ${m.icon}`;
          if (!found.has(key)) found.set(key, { ...m, scene: scene.name });
        }
        await page.close();
        count++;
        continue;
      }
      const file = join(out, `${scene.name}_${w}x${h}.png`);
      await page.screenshot({ path: file });
      const unknown = await page.evaluate(() => window.__CALCIFER_UNKNOWN__);
      if (unknown.length) console.log(`  (모르는 명령: ${[...new Set(unknown)].join(", ")})`);
      console.log(file);
      count++;
      await page.close();
    }
  };
  const worker = async () => {
    for (let scene = queue.shift(); scene; scene = queue.shift()) {
      try {
        await run(scene);
      } catch (e) {
        broken.push(`${scene.name} ${scene.at ?? ""}: ${e.message.split("\n").slice(0, 4).join(" ")}`);
      }
    }
  };
  await Promise.all(Array.from({ length: 6 }, worker));
} finally {
  await browser.close();
  await server.close();
}
if (align) {
  for (const m of [...found.values()].sort((x, y) => Math.abs(y.diff) - Math.abs(x.diff))) console.log(`${m.diff > 0 ? "+" : ""}${m.diff}px  ${m.where}  [${m.icon}]  (${m.scene})`);
  console.log(`장면 ${count}개를 쟀어요. 아이콘과 글자 가운데가 0.5px 넘게 어긋난 곳: ${found.size}`);
} else console.log(`장면 ${count}장을 찍었어요: ${out}`);
if (broken.length) {
  console.log(`깨진 장면 ${broken.length}개:\n${broken.join("\n")}`);
  process.exitCode = 1;
}
