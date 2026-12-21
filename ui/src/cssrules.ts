// 화면 코드 CSS 를 읽는 시험용 도구(buttons.test·colors.test 가 함께 쓴다)
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

export function svelteFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? svelteFiles(join(dir, e.name)) : e.name.endsWith(".svelte") ? [join(dir, e.name)] : [],
  );
}

export const styleOf = (f: string) => /<style[^>]*>([\s\S]*?)<\/style>/.exec(readFileSync(f, "utf8"))?.[1] ?? "";
export const short = (f: string) => f.split("/src/").pop() ?? f;

/** CSS 규칙을 [선택자 하나, 선언 본문] 으로 푼다(@media 안 규칙 포함, 주석 제외) */
export function rules(css: string): [string, string][] {
  const out: [string, string][] = [];
  const clean = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const m of clean.matchAll(/([^{}]+)\{([^{}]*)\}/g))
    for (const sel of m[1].split(",")) out.push([sel.trim().replace(/\s+/g, " "), m[2]]);
  return out;
}
