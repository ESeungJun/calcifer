// 엔진 글 번역 검사(이슈 246, docs/RULES.md 16번). 저장소 루트에서: node scripts/harness/check-i18n-rust.mjs [폴더 …]
// 기본 폴더: crates/calcifer-core/src, src-tauri/src
// 찾는 것
//   1) tr!("…") 로 감싸지 않은 한국어 문자열
//   2) 영어 사전(crates/calcifer-core/src/i18n/en/*.rs)에 없는 tr! 문장, 코드에서 쓰지 않는 사전 문장
// 안 보는 것: 주석, `#[cfg(test)] mod …{}` 안, i18n 폴더, 같은 줄이나 바로 윗줄에 `i18n-ok` 가 있는 줄,
//   `// i18n-ok-begin: 이유` 와 `// i18n-ok-end` 사이(AI 에게 보내는 긴 지시 등)
import { readFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { join, relative } from "node:path";

const roots = process.argv.slice(2).length ? process.argv.slice(2) : ["crates/calcifer-core/src", "src-tauri/src"];
const dictDir = roots.map((r) => join(r, "i18n", "en")).find((d) => existsSync(d)) ?? "crates/calcifer-core/src/i18n/en";
const HANGUL = /[ㄱ-ㆎ가-힣]/;

function files(dir) {
  const out = [];
  if (!existsSync(dir)) return out;
  for (const n of readdirSync(dir)) {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) out.push(...files(p));
    else if (n.endsWith(".rs")) out.push(p);
  }
  return out;
}

function unescape(s) {
  return s.replace(/\\(u\{([0-9a-fA-F]+)\}|x([0-9a-fA-F]{2})|n|t|r|0|\\|"|'|\n\s*)/g, (m, e, u, x) => {
    if (u) return String.fromCodePoint(parseInt(u, 16));
    if (x) return String.fromCharCode(parseInt(x, 16));
    if (e.startsWith("\n")) return ""; // 줄 끝 \ 는 줄바꿈과 앞 공백을 없앤다
    return { n: "\n", t: "\t", r: "\r", 0: "\0", "\\": "\\", '"': '"', "'": "'" }[e];
  });
}

/** 문자열·주석을 가른 토큰 목록: { kind: "str"|"code", text, value?, at } */
function tokens(src) {
  const out = [];
  let i = 0;
  let code = "";
  let codeAt = 0;
  const flush = () => {
    if (code) out.push({ kind: "code", text: code, at: codeAt });
    code = "";
  };
  while (i < src.length) {
    const c = src[i];
    const n = src[i + 1];
    if (c === "/" && n === "/") {
      const e = src.indexOf("\n", i);
      const end = e < 0 ? src.length : e;
      flush();
      out.push({ kind: "comment", text: src.slice(i, end), at: i });
      i = end;
      codeAt = i;
      continue;
    }
    if (c === "/" && n === "*") {
      let depth = 1;
      let j = i + 2;
      while (j < src.length && depth > 0) {
        if (src[j] === "/" && src[j + 1] === "*") (depth++, (j += 2));
        else if (src[j] === "*" && src[j + 1] === "/") (depth--, (j += 2));
        else j++;
      }
      flush();
      out.push({ kind: "comment", text: src.slice(i, j), at: i });
      i = j;
      codeAt = i;
      continue;
    }
    // 원문 문자열 r"…", r#"…"#, br#"…"#
    const raw = /^(b?r)(#*)"/.exec(src.slice(i, i + 12));
    if (raw && !/[A-Za-z0-9_]/.test(src[i - 1] ?? "")) {
      const hashes = raw[2];
      const start = i + raw[0].length;
      const close = src.indexOf(`"${hashes}`, start);
      const end = close < 0 ? src.length : close;
      flush();
      out.push({ kind: "str", value: src.slice(start, end), at: i });
      i = end + 1 + hashes.length;
      codeAt = i;
      continue;
    }
    if (c === '"' || (c === "b" && n === '"' && !/[A-Za-z0-9_]/.test(src[i - 1] ?? ""))) {
      const start = c === "b" ? i + 2 : i + 1;
      let j = start;
      while (j < src.length && src[j] !== '"') j += src[j] === "\\" ? 2 : 1;
      flush();
      out.push({ kind: "str", value: unescape(src.slice(start, j)), at: i });
      i = j + 1;
      codeAt = i;
      continue;
    }
    // 글자 하나 '가' · '\n' · '\u{1f}' (수명 'a 는 닫는 따옴표가 바로 오지 않아 코드로 둔다)
    if (c === "'") {
      const m = /^'(\\u\{[0-9a-fA-F]+\}|\\.|[^\\'])'/u.exec(src.slice(i, i + 14));
      if (m) {
        flush();
        out.push({ kind: "char", value: m[1], at: i });
        i += m[0].length;
        codeAt = i;
        continue;
      }
    }
    if (!code) codeAt = i;
    code += c;
    i++;
  }
  flush();
  return out;
}

function lineOf(src, at) {
  let n = 1;
  for (let i = 0; i < at; i++) if (src.charCodeAt(i) === 10) n++;
  return n;
}

/** `#[cfg(test)]` 뒤 mod 의 { … } 범위들 */
function testRanges(toks) {
  const ranges = [];
  for (let k = 0; k < toks.length; k++) {
    const t = toks[k];
    if (t.kind !== "code") continue;
    const m = /#\[cfg\(test\)\]\s*(pub(\([^)]*\))?\s*)?mod\s+\w+\s*\{/.exec(t.text);
    if (!m) continue;
    let depth = 0;
    let started = false;
    let startAt = t.at + m.index;
    for (let q = k; q < toks.length; q++) {
      const u = toks[q];
      if (u.kind !== "code") continue;
      const from = q === k ? m.index + m[0].length - 1 : 0;
      for (let p = from; p < u.text.length; p++) {
        if (u.text[p] === "{") (depth++, (started = true));
        else if (u.text[p] === "}") {
          depth--;
          if (started && depth === 0) {
            ranges.push([startAt, u.at + p]);
            q = toks.length;
            break;
          }
        }
      }
    }
  }
  return ranges;
}

const problems = [];
const used = new Map();

for (const root of roots) {
  for (const path of files(root).sort()) {
    const rel = relative(".", path);
    if (/[\\/]i18n([\\/]|\.rs$)/.test(rel)) continue;
    const src = readFileSync(path, "utf8");
    const lines = src.split("\n");
    const toks = tokens(src);
    const tests = testRanges(toks);
    // i18n-ok-begin … i18n-ok-end 줄 범위
    const blocks = [];
    let open = null;
    lines.forEach((l, idx) => {
      if (/\/\/.*i18n-ok-begin/.test(l)) open = idx + 1;
      else if (/\/\/.*i18n-ok-end/.test(l) && open !== null) (blocks.push([open, idx + 1]), (open = null));
    });
    const skip = (at, line) =>
      tests.some(([a, b]) => at >= a && at <= b) ||
      /i18n-ok/.test(lines[line - 1] ?? "") ||
      /i18n-ok/.test(lines[line - 2] ?? "") ||
      blocks.some(([a, b]) => line >= a && line <= b);
    for (let k = 0; k < toks.length; k++) {
      const t = toks[k];
      if (t.kind !== "str") continue;
      const line = lineOf(src, t.at);
      // 바로 앞 코드가 `tr!(` 로 끝나면 번역할 문장
      const prev = toks[k - 1];
      const isTr = prev?.kind === "code" && /(^|[^\w])tr!\s*\(\s*$/.test(prev.text);
      if (isTr) {
        if (!skip(t.at, line) && !used.has(t.value)) used.set(t.value, `${rel}:${line}`);
        continue;
      }
      if (HANGUL.test(t.value) && !skip(t.at, line)) problems.push(`${rel}:${line}: 감싸지 않은 문자열: ${JSON.stringify(t.value.slice(0, 40))}`);
    }
  }
}

// 영어 사전: ENTRIES 안의 ("한국어", "영어") 짝
const dict = new Map();
for (const path of files(dictDir)) {
  const rel = relative(".", path);
  const src = readFileSync(path, "utf8");
  const strs = tokens(src).filter((t) => t.kind === "str");
  for (let k = 0; k + 1 < strs.length; k += 2) {
    const key = strs[k].value;
    if (dict.has(key)) problems.push(`${rel}:${lineOf(src, strs[k].at)}: 사전에 같은 문장이 또 있어요(${dict.get(key)}): ${JSON.stringify(key.slice(0, 40))}`);
    else dict.set(key, `${rel}:${lineOf(src, strs[k].at)}`);
  }
}
for (const [s, where] of used) if (!dict.has(s)) problems.push(`${where}: 영어 사전에 없는 문장: ${JSON.stringify(s.slice(0, 60))}`);
for (const [k, where] of dict) if (!used.has(k)) problems.push(`${where}: 코드에서 쓰지 않는 사전 문장: ${JSON.stringify(k.slice(0, 60))}`);

if (problems.length) {
  console.log(problems.join("\n"));
  console.log(`\n엔진 글 번역 검사: ${problems.length}곳`);
  console.log(
    "Fix: 사용자에게 보이는 한국어는 tr!(\"…\") 로 쓰고(값 자리는 {이름}, tr!(\"…{p}…\", p = …)), crates/calcifer-core/src/i18n/en/<영역>.rs 에 영어를 더해요. AI 에게 보내는 지시·화면과 주고받는 값은 `// i18n-ok: 이유`(긴 덩어리는 i18n-ok-begin/end)로 둬요.",
  );
  process.exitCode = 1; // exit(1) 은 파이프로 보낸 긴 출력을 다 쓰기 전에 끊는다
} else {
  console.log(`엔진 글 번역 검사: 통과(문장 ${used.size}개)`);
}
