// @vitest-environment node
import { expect, test } from "vitest";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

// 어두운 값은 tokens.css 두 곳(data-theme="dark", 컴퓨터 설정 따라가기)에 적어요. 한쪽만 고치면 색이 조용히 갈라지니 같은지 본다.
const css = readFileSync(fileURLToPath(new URL("./tokens.css", import.meta.url)), "utf8");

function block(after: string): Record<string, string> {
  const start = css.indexOf("{", css.indexOf(after)) + 1;
  const body = css.slice(start, css.indexOf("}", start));
  return Object.fromEntries(
    [...body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]),
  );
}

test("어두운 토큰 두 벌이 같다", () => {
  const fixed = block(':root[data-theme="dark"]');
  const system = block(':root:not([data-theme="light"])');
  expect(Object.keys(fixed).length).toBeGreaterThan(20);
  expect(system).toEqual(fixed);
});
