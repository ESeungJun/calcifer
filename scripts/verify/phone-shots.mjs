// 휴대폰에서 보기(이슈 156·399) 화면을 진짜 서버(예제 lan_qa)로 띄워 휴대폰 크기로 찍는다.
// 쓰는 법: node scripts/verify/phone-shots.mjs <사진을 둘 폴더>
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { createInterface } from "node:readline";
import { webkit } from "playwright";

const out = process.argv[2];
if (!out) throw new Error("사진을 둘 폴더를 주세요");
mkdirSync(out, { recursive: true });
const qa = spawn("cargo", ["run", "-q", "-p", "calcifer-core", "--example", "lan_qa", "--", ".work/verify/phone"], { stdio: ["ignore", "pipe", "inherit"] });
const url = await new Promise((ok, no) => {
  createInterface({ input: qa.stdout }).on("line", (l) => l.startsWith("approve ") && ok(l.slice(8).replace(/\/\/[^:/]+:/, "//127.0.0.1:"))); // 방화벽이 켜진 맥에서도 되게
  qa.on("exit", () => no(new Error("서버가 뜨지 않았어요")));
});
const browser = await webkit.launch();
try {
  for (const colorScheme of ["light", "dark"]) {
    const ctx = await browser.newContext({ viewport: { width: 375, height: 740 }, deviceScaleFactor: 2, colorScheme, locale: "ko-KR" });
    const page = await ctx.newPage();
    await page.goto(url);
    await page.waitForTimeout(600);
    await page.screenshot({ path: `${out}/휴대폰-확인-${colorScheme}.png` });
    await ctx.close();
  }
} finally {
  await browser.close();
  qa.kill();
}
