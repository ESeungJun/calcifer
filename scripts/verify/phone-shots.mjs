// 휴대폰에서 보기(이슈 156·399) 화면을 진짜 서버(예제 lan_qa)로 띄워 휴대폰 크기로 찍는다.
// 쓰는 법: node scripts/verify/phone-shots.mjs <사진을 둘 폴더>
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { createInterface } from "node:readline";
import { webkit } from "playwright";

const out = process.argv[2];
if (!out) throw new Error("사진을 둘 폴더를 주세요");
mkdirSync(out, { recursive: true });
const browser = await webkit.launch();
// 주소의 코드는 한 번만 쓰이므로 밝기마다 서버를 새로 띄운다
for (const colorScheme of ["light", "dark"]) {
  const qa = spawn("cargo", ["run", "-q", "-p", "calcifer-core", "--example", "lan_qa", "--", ".work/verify/phone"], { stdio: ["ignore", "pipe", "inherit"] });
  const said = [];
  const url = await new Promise((ok, no) => {
    createInterface({ input: qa.stdout }).on("line", (l) => {
      said.push(l);
      if (l.startsWith("approve ")) ok(l.slice(8).replace(/\/\/[^:/]+:/, "//127.0.0.1:")); // 방화벽이 켜진 맥에서도 되게
    });
    qa.on("exit", () => no(new Error("서버가 뜨지 않았어요")));
  });
  const bad = [];
  try {
    const ctx = await browser.newContext({ viewport: { width: 375, height: 740 }, deviceScaleFactor: 2, colorScheme, locale: "ko-KR" });
    const page = await ctx.newPage();
    page.on("pageerror", (e) => bad.push(String(e)));
    page.on("console", (m) => m.type() === "error" && !/401|connect to the server/.test(m.text()) && bad.push(m.text()));
    const shot = (n) => page.screenshot({ path: `${out}/휴대폰-${n}-${colorScheme}.png` });
    const origin = new URL(url).origin;
    await page.goto(origin);
    await page.waitForSelector("#pair:not([hidden])");
    await shot("1묶기전");
    await page.goto(url); // 같은 문서의 # 만 바뀐다
    await page.waitForSelector("#chats:not([hidden]) li");
    if (new URL(page.url()).hash) bad.push("코드가 주소에 남았어요");
    const code = new URL(url).hash.slice(1);
    if (await page.evaluate((c) => localStorage.getItem("calcifer-key") === c, code)) bad.push("QR 값을 그대로 비밀값으로 써요");
    await shot("2목록");
    await page.locator(".row").first().evaluate((b) => b.click());
    await page.waitForSelector(".btn.go:enabled"); // 나타난 뒤 잠깐 잠겨 있다
    await shot("3확인");
    if (await page.locator(".ai b").count()) bad.push("답의 태그가 글자로 보이지 않아요");
    await page.setViewportSize({ width: 740, height: 360 });
    await shot("3확인-가로");
    await page.setViewportSize({ width: 375, height: 740 });
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    if (wide > 0) bad.push(`가로로 ${wide}px 넘쳐요`);
    await page.locator(".btn.go:enabled").evaluate((b) => b.click());
    await page.waitForTimeout(400);
    await shot("4시작함");
    await page.waitForTimeout(1800);
    if (!said.includes("answer qa-chat 1 true")) bad.push("답이 컴퓨터에 가지 않았어요");
    await page.goBack();
    await page.waitForSelector("#chats:not([hidden])");
    await page.locator(".row").nth(2).evaluate((b) => b.click());
    await page.waitForSelector("#thread:not([hidden]) .quiet");
    await shot("5새답");
    qa.kill();
    await page.waitForSelector("#thread .offline:not([hidden])", { timeout: 8000 });
    await shot("6끊김");
    await ctx.close();
  } finally {
    qa.kill();
  }
  if (bad.length) {
    console.error(`${colorScheme}: ${bad.join("\n")}`);
    process.exitCode = 1;
  }
}
await browser.close();
