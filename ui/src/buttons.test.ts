// 단추 모양은 base.css 의 공용 .btn 한 곳에서만 정한다(이슈 431, RULES 19).
// 화면 코드의 .btn 규칙에 색·테두리·그림자를 다시 적으면 화면마다 모양이 갈라진다. 자리 값(padding·gap 등)만 덮어쓴다.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";

const LOOK = /^(background|background-color|border|border-color|box-shadow|color)$/;
// 위험 단추(지우기 등)의 빨간 글자는 화면이 정하는 뜻이라 둔다
const ALLOW = new Set([".btn.danger|color"]);

function svelteFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? svelteFiles(join(dir, e.name)) : e.name.endsWith(".svelte") ? [join(dir, e.name)] : [],
  );
}

/** 화면 코드에서 .btn 자체를 꾸미는 규칙의 모양 선언을 찾는다(.list .btn 같은 자리 규칙도 포함) */
export function btnLooks(css: string): string[] {
  const found: string[] = [];
  const clean = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const m of clean.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    for (const sel of m[1].split(",").map((s) => s.trim().replace(/\s+/g, " "))) {
      const last = sel.split(" ").pop() ?? "";
      if (!/^\.btn([.:]|$)/.test(last)) continue;
      for (const decl of m[2].split(";")) {
        const prop = decl.split(":")[0].trim();
        if (LOOK.test(prop) && !ALLOW.has(`${last.replace(/:.*$/, "")}|${prop}`)) found.push(`${sel} { ${decl.trim()} }`);
      }
    }
  }
  return found;
}

test("검사기가 화면 코드의 단추 색 덮어쓰기를 찾는다", () => {
  expect(btnLooks(".btn { padding: 6px 12px; }")).toEqual([]);
  expect(btnLooks(".btn.danger { color: var(--danger); }")).toEqual([]);
  expect(btnLooks(".row .btn:hover { background: var(--surface-hover); }")).toHaveLength(1);
  expect(btnLooks(".btn.primary { background: var(--primary); border-color: var(--primary); }")).toHaveLength(2);
  expect(btnLooks(".btnrow { background: red; }")).toEqual([]);
});

test("화면 코드는 단추 색·테두리·그림자를 다시 정하지 않는다", () => {
  const files = svelteFiles(join(__dirname));
  expect(files.length).toBeGreaterThan(30); // 화면 파일을 실제로 읽었는지
  const bad = files.flatMap((f) => {
    const css = /<style[^>]*>([\s\S]*?)<\/style>/.exec(readFileSync(f, "utf8"))?.[1] ?? "";
    return btnLooks(css).map((x) => `${f.split("/src/").pop()}: ${x}`);
  });
  expect(bad, "base.css 의 공용 .btn·.btn.primary·.btn.ghost 를 쓰고 자리 값만 덮어쓰세요").toEqual([]);
});
