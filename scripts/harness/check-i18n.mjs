// 화면 글 번역 검사(이슈 246, docs/RULES.md). 저장소 루트에서: node scripts/harness/check-i18n.mjs [ui/src 폴더] [예외 파일]
// 찾는 것
//   1) t("…")·tk("…") 로 감싸지 않은 한국어: 화면 글자, 속성 값, 문자열, 템플릿 문자열(주석은 보지 않음)
//   2) t 안에 템플릿 문자열(`…${x}`): 사전에서 찾을 수 없어 {이름} 자리로 써야 함
//   3) 영어 사전(i18n/en/*.ts)에 없는 문장, 코드에서 쓰지 않는 사전 문장, 영역마다 다르게 번역한 같은 문장
// 안 보는 것: *.test.ts, i18n 폴더, 예외 파일에 적은 파일, 같은 줄이나 바로 윗줄에 `i18n-ok: 이유` 가 있는 줄
// 화면 코드와 .ts 를 Svelte 컴파일러로 읽는다(.ts 는 <script lang="ts"> 로 감싸서). 주석은 구문 트리에 들어가지 않는다.
import { parse } from "svelte/compiler";
import { readFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { join, relative } from "node:path";

const root = process.argv[2] ?? "ui/src";
const allowFile = process.argv[3] ?? "scripts/harness/i18n.allow";
const HANGUL = /[ㄱ-ㆎ가-힣]/;
const allow = new Set(
  existsSync(allowFile)
    ? readFileSync(allowFile, "utf8").split("\n").map((l) => l.replace(/#.*/, "").trim()).filter(Boolean)
    : [],
);

function files(dir) {
  const out = [];
  for (const n of readdirSync(dir)) {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) out.push(...files(p));
    else if (/\.(svelte|ts)$/.test(n)) out.push(p);
  }
  return out;
}

const PRE = '<script lang="ts">';
function ast(path) {
  const src = readFileSync(path, "utf8");
  const svelte = path.endsWith(".svelte");
  const code = svelte ? src : `${PRE}${src}</script>`;
  return { src, shift: svelte ? 0 : PRE.length, tree: parse(code, { modern: true }) };
}

function lineOf(src, at) {
  let n = 1;
  for (let i = 0; i < at && i < src.length; i++) if (src.charCodeAt(i) === 10) n++;
  return n;
}

/** 구문 트리를 돌며 (노드, 부모, 부모의 칸 이름)을 넘긴다 */
function walk(node, visit, parent = null, key = null) {
  if (!node || typeof node !== "object") return;
  if (Array.isArray(node)) {
    for (const n of node) walk(n, visit, parent, key);
    return;
  }
  if (typeof node.type === "string") {
    if (visit(node, parent, key) === false) return;
    parent = node;
  }
  for (const k of Object.keys(node)) {
    if (k === "parent" || k === "loc" || k === "metadata") continue;
    const v = node[k];
    if (v && typeof v === "object") walk(v, visit, parent, k);
  }
}

const isMark = (n) => n?.type === "CallExpression" && n.callee?.type === "Identifier" && (n.callee.name === "t" || n.callee.name === "tk");
const strOf = (n) =>
  n?.type === "Literal" && typeof n.value === "string" ? n.value : n?.type === "TemplateLiteral" && n.expressions.length === 0 ? n.quasis[0].value.cooked : null;

const problems = [];
const used = new Map(); // 문장 → 처음 쓴 곳

for (const path of files(root).sort()) {
  const rel = relative(".", path);
  if (/\.test\.ts$/.test(path) || /[\\/]i18n[\\/]/.test(path) || allow.has(rel)) continue;
  let parsed;
  try {
    parsed = ast(path);
  } catch (e) {
    problems.push(`${rel}: 읽지 못했어요(${e.message})`);
    continue;
  }
  const { src, shift, tree } = parsed;
  const lines = src.split("\n");
  // 같은 줄의 i18n-ok, 또는 주석만 있는 바로 윗줄의 i18n-ok. 코드 줄 끝의 i18n-ok 는 그 줄만 면제한다(코드 리뷰)
  const ok = (line) => /i18n-ok/.test(lines[line - 1] ?? "") || /^\s*(\/\/|\/\*|\*|<!--).*i18n-ok/.test(lines[line - 2] ?? "");
  const report = (at, msg) => {
    const line = lineOf(src, at - shift);
    if (!ok(line)) problems.push(`${rel}:${line}: ${msg}`);
  };
  function visitor(n) {
    if (n.type === "StyleSheet" || n.type === "Style") return false;
    // t("…") 의 첫 칸은 번역할 문장. 나머지 칸(값)은 계속 본다
    if (isMark(n)) {
      const a = n.arguments[0];
      const s = strOf(a);
      if (s !== null && !used.has(s)) used.set(s, `${rel}:${lineOf(src, a.start - shift)}`);
      else if (s === null && a?.type === "TemplateLiteral") report(a.start, "t 안에서는 `…${x}` 대신 t(\"…{x}…\", { x }) 로 써요");
      // t(x ? "가" : "나")·t("가" + x) 처럼 첫 칸이 식이면 안의 한국어도 본다(사전과 대조할 수 없으니 t 를 바깥으로)
      else if (s === null && a) walk(a, visitor);
      for (const rest of n.arguments.slice(1)) walk(rest, visitor);
      return false;
    }
    if (n.type === "Text" && HANGUL.test(n.data ?? "")) report(n.start, `감싸지 않은 화면 글: ${JSON.stringify((n.data ?? "").trim().slice(0, 40))}`);
    else if (n.type === "Literal" && typeof n.value === "string" && HANGUL.test(n.value)) report(n.start, `감싸지 않은 문자열: ${JSON.stringify(n.value.slice(0, 40))}`);
    else if (n.type === "TemplateElement" && HANGUL.test(n.value?.cooked ?? "")) report(n.start, `감싸지 않은 템플릿 문자열: ${JSON.stringify((n.value.cooked ?? "").slice(0, 40))}`);
    return true;
  }
  walk(tree, visitor);
}

// 영어 사전
const enDir = join(root, "i18n", "en");
const dict = new Map(); // 문장 → [값 원문, 파일]
if (existsSync(enDir)) {
  for (const path of files(enDir)) {
    if (path.endsWith("index.ts")) continue;
    const rel = relative(".", path);
    const { src, shift, tree } = ast(path);
    walk(tree, (n) => {
      if (n.type === "Property" && n.key?.type === "Literal" && typeof n.key.value === "string") {
        const k = n.key.value;
        const v = src.slice(n.value.start - shift, n.value.end - shift);
        const before = dict.get(k);
        if (before && before[0] !== v) problems.push(`${rel}: 같은 문장을 다르게 번역했어요(${before[1]} 와 다름): ${JSON.stringify(k.slice(0, 40))}`);
        else if (!before) dict.set(k, [v, rel]);
        return false;
      }
      return true;
    });
  }
}
for (const [s, where] of used) if (!dict.has(s)) problems.push(`${where}: 영어 사전에 없는 문장: ${JSON.stringify(s.slice(0, 60))}`);
for (const [k, [, rel]] of dict) if (!used.has(k)) problems.push(`${rel}: 코드에서 쓰지 않는 사전 문장: ${JSON.stringify(k.slice(0, 60))}`);

if (problems.length) {
  console.log(problems.join("\n"));
  console.log(`\n화면 글 번역 검사: ${problems.length}곳`);
  console.log(
    "Fix: 한국어 문장을 t(\"…\") 로 감싸고(목록은 tk), ui/src/i18n/en/<영역>.ts 에 영어를 더해요. 번역하면 안 되는 글(AI 에게 보내는 지시 등)은 그 줄이나 윗줄에 `// i18n-ok: 이유` 를 적어요.",
  );
  process.exitCode = 1; // exit(1) 은 파이프로 보낸 긴 출력을 다 쓰기 전에 끊는다
} else {
  console.log(`화면 글 번역 검사: 통과(문장 ${used.size}개)`);
}
