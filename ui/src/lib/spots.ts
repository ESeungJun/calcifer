// 바뀐 곳 찾기(이슈 443): 엔진이 준 줄 비교를 '아메리카노 3,800원 → 4,000원'처럼 읽을 수 있는 말로 바꾼다.
// 화면을 모르는 순수 함수다. 글로 보여 줄 수 없는 바뀜(색·태그·코드)은 버리지 않고 세어 알린다.
import type { DiffLine } from "../app";

export type Piece = { op: "same" | "del" | "add"; text: string };
export type Spot =
  | { kind: "add" | "del"; text: string }
  /** 한 줄 안에서 바뀐 말만 */
  | { kind: "mod"; pieces: Piece[] }
  /** 문장을 통째로 새로 씀: 전과 지금을 따로 */
  | { kind: "mod"; before: string; after: string };
export type FileSort = "text" | "table" | "page" | "style" | "code" | "data";

const SORTS: [FileSort, RegExp][] = [
  ["page", /\.(html?|xhtml)$/i],
  ["style", /\.(css|scss|sass|less)$/i],
  ["code", /\.(m?[jt]sx?|cjs|svelte|vue|astro|py|rb|php|java|kts?|swift|go|rs|c|h|cc|cpp|cs|sh|bat|cmd|ps1|sql|lua|dart|svg)$/i],
  ["data", /\.(json|ya?ml|toml|ini|xml)$/i],
  ["table", /\.(csv|tsv|xlsx?|ods)$/i],
];
export const sortOf = (path: string): FileSort => SORTS.find(([, re]) => re.test(path))?.[0] ?? "text";

/** 이보다 긴 줄(한 줄로 압축한 파일 등)은 글로 풀지 않고 풀지 못했다고 알린다 */
const LINE_MAX: Record<FileSort, number> = { text: 20_000, table: 20_000, page: 5_000, style: 5_000, code: 5_000, data: 5_000 };
/** 표의 칸 사이 */
const BAR = " | ";
/** 비슷하다고 보고 짝짓는 값. 낮으면 남남인 줄이 한 짝이 된다 */
const ALIKE = 0.35;
/** 짝짓기·낱말 맞추기 계산 한도 */
const PAIRS_MAX = 10_000;
const TOKENS_MAX = 4_000_000;
/** 이보다 짧으면 많이 바뀌었어도 한 줄로 잇는다 */
const SHORT = 20;
const TEXT_MAX = 400;

const squeeze = (s: string) => s.replace(/\s+/g, " ").trim();

const NAMED = new Map([["lt", "<"], ["gt", ">"], ["quot", '"'], ["apos", "'"], ["nbsp", " "], ["amp", "&"]]);

/** 보이지 않는 글자와 글 방향을 바꾸는 글자를 `[U+202E]` 처럼 드러낸다. 그대로 두면 전과 지금이 뒤집히거나 똑같아 보인다.
 *  (대상은 엔진 team.rs `invisible` 과 같고, 이모지를 잇는 U+200D 는 그대로 둔다) */
export function visible(s: string): string {
  const emojiBefore = (at: number) => /[\p{Extended_Pictographic}\uFE0F\u{1F3FB}-\u{1F3FF}]/u.test([...s.slice(Math.max(0, at - 2), at)].pop() ?? "");
  return s.replace(/[\u00AD\u061C\u180E\u200B-\u200F\u202A-\u202E\u2060-\u2064\u2066-\u2069\uFEFF]/g, (c, at: number) =>
    c === "\u200D" && emojiBefore(at) ? c : `[U+${c.charCodeAt(0).toString(16).toUpperCase().padStart(4, "0")}]`,
  );
}

function entities(s: string): string {
  return s.replace(/&(?:#(\d{1,7})|#x([\da-f]{1,6})|([a-z]+));/gi, (all, dec, hex, name) => {
    if (name) return NAMED.get(name.toLowerCase()) ?? all;
    const code = dec ? Number(dec) : parseInt(hex, 16);
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : all;
  });
}

function cells(line: string, sep: string): string {
  const out: string[] = [];
  let cell = "";
  let quoted = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c === '"') {
      if (quoted && line[i + 1] === '"') cell += line[++i];
      else quoted = !quoted;
    } else if (c === sep && !quoted) {
      out.push(cell);
      cell = "";
    } else cell += c;
  }
  const all = [...out, cell].map(squeeze);
  return all.some(Boolean) ? all.join(BAR) : "";
}

/** 코드 줄에서 사람이 읽는 글: 한글처럼 ASCII 가 아닌 글자가 든 따옴표 글과 태그 사이 글. 있으면 옆의 숫자 값도 */
function literals(line: string): string {
  // `price: 3800,` 처럼 이름과 값만 있는 줄은 값이 곧 내용이다
  const pair = line.length < 300 && line.match(/^["']?([\p{L}\p{N}_-]+(?: [\p{L}\p{N}_-]+)*)["']? ?: ?(?:"([^"]*)"|'([^']*)'|(-?\d[\d.,]*\d|-?\d)) ?[,;]?$/u);
  if (pair) return `${pair[1]}: ${pair[2] ?? pair[3] ?? pair[4]}`;
  if (/^\s*(\/\/|\/\*|\*|#|--|<!--)/.test(line)) return "";
  const found: string[] = [];
  let words = false;
  for (const m of line.matchAll(/"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'|`((?:[^`\\]|\\.)*)`|>([^<>{}]+)<|:\s*(-?\d[\d.,]*\d|-?\d)/g)) {
    const text = m[1] ?? m[2] ?? m[3] ?? m[4];
    if (text === undefined) found.push(m[5]);
    else if (/[^\x00-\x7f]/.test(text) && /\p{L}/u.test(text)) {
      found.push(text);
      words = true;
    }
  }
  return words ? found.join(" ").replace(/<[^<>]*>/g, " ") : "";
}

const attrs = (tag: string) => [...tag.matchAll(/([\w:.-]{1,60}) ?= ?"([^"]*)"/g)].map((m) => `${m[1]}: ${m[2]}`);

/** 링크 주소·전화번호·사진처럼 글은 아니지만 바뀌면 알아야 하는 것 */
function links(line: string, sort: FileSort): string {
  const found: string[] = [];
  if (sort === "text") for (const m of line.matchAll(/\]\(([^)\s]+)/g)) found.push(m[1]);
  if (sort === "page" || sort === "code")
    for (const tag of line.matchAll(/<(?:a|img|source|video|audio|iframe|input|textarea|button)\b[^>]*/gi))
      for (const m of tag[0].matchAll(/\s(?:href|src|alt|title|placeholder|value)\s*=\s*"([^"{}]+)"/gi)) found.push(entities(m[1]).replace(/^(tel|mailto):/i, ""));
  return squeeze(found.join(" "));
}

/** 앞줄에서 시작한 태그의 끝(`class="a">글`)을 뗀다 */
function dropTagEnd(line: string): string {
  const end = line.indexOf(">");
  const open = line.indexOf("<");
  return end >= 0 && (open < 0 || end < open) && line.slice(0, end).includes('="') ? line.slice(end + 1) : line;
}

/** 줄 하나에서 화면이나 문서로 읽히는 글. 없으면 "".
 *  파일은 믿을 수 없는 입력이라, 이어진 빈칸을 먼저 줄이고 끝까지 갔다 되짚는 정규식을 쓰지 않는다(화면이 멈추지 않게) */
export function shown(raw: string, sort: FileSort): string {
  const line = sort === "table" ? raw : squeeze(raw);
  if (raw.length > LINE_MAX[sort] || !line) return "";
  if (sort === "style") return "";
  if (sort === "code") return squeeze(literals(line));
  if (sort === "table") return cells(line, line.includes("\t") ? "\t" : ",");
  if (sort === "data") {
    const s = squeeze(entities(line.replace(/<[^<>]*>/g, (tag) => ` ${attrs(tag).join(", ")} `)).replace(/["{}[\]]/g, " ").replace(/,\s*$/, ""));
    return /[\p{L}\p{N}]/u.test(s) ? s.replace(/\s+([:,])/g, "$1") : "";
  }
  if (sort === "page") {
    // 태그로 시작하지 않는 줄은 <script>·<style> 안이거나 태그의 이어진 줄일 수 있다. `&amp;` 의 ; 은 코드가 아니다
    const inner = !/^\s*</.test(line);
    if (inner && (/[{};]\s*$|=>|^\s*(\/\/|\/\*|@)|\b(const|let|var|function|return)\s/.test(entities(line)) || /^\s*[\w:@-]+="[^"]*"\s*\/?>?\s*$/.test(line)))
      return squeeze(literals(line));
    return squeeze(
      entities(
        dropTagEnd(line)
          .replace(/<!--.*?(-->|$)/g, " ")
          .replace(/<(script|style)\b.*?(<\/\1>|$)/gi, " ")
          .replace(/<[^>]*(>|$)/g, " "),
      ),
    );
  }
  let s = line.trim();
  if (/^[|:\s*_=-]+$/.test(s)) return ""; // 표 구분선·가로선
  // 번호는 맨 앞 하나만. '12. 24. 휴무' 는 목록 번호가 아니라 날짜다
  s = s.replace(/^(?:>\s?)+/, "").replace(/^(?:#{1,6}|[-*+•]|\d+[.)](?!\s*\d))\s+/, "");
  s = s.replace(/!?\[([^[\]]*)\]\([^()]*\)/g, "$1").replace(/\*\*|__|`/g, "");
  if (/^\|.*\|$/.test(s)) return s.slice(1, -1).split("|").map(squeeze).join(BAR);
  return squeeze(s);
}

function grams(s: string): Map<string, number> {
  const out = new Map<string, number>();
  for (let i = 0; i < s.length - 1; i++) out.set(s.slice(i, i + 2), (out.get(s.slice(i, i + 2)) ?? 0) + 1);
  return out;
}

function alike(a: string, b: string, ga: Map<string, number>, gb: Map<string, number>): number {
  if (a === b) return 1;
  let both = 0;
  const [few, many] = ga.size <= gb.size ? [ga, gb] : [gb, ga]; // 아주 긴 줄과 짧은 줄 여럿을 견줄 때 느려지지 않게
  for (const [g, n] of few) both += Math.min(n, many.get(g) ?? 0);
  const all = a.length + b.length - 2;
  return all > 0 ? (2 * both) / all : 0;
}

const NUM = /\d+(?:[.,:]\d+)*/g;

/** 그 줄이 무엇에 대한 것인지. 표는 글자가 든 첫 칸, 글은 숫자 앞의 짧은 말('라떼 4,300원' → '라떼'). 문장이면 "" */
function nameOf(s: string): string {
  if (s.includes(BAR)) {
    const c = s.split(BAR);
    return c.find((x) => /\p{L}/u.test(x)) ?? c[0];
  }
  const at = s.search(/\d/);
  const name = at > 0 ? s.slice(0, at).trim() : "";
  return name.length <= SHORT && /\p{L}/u.test(name) ? name : "";
}

/** 짝을 찾을 때 쓰는 열쇠. 앞의 것일수록 확실하다 */
const KEYS: ((s: string) => string)[] = [
  // 표는 이름 + 첫 칸(날짜·번호), 글은 마지막 숫자 앞 전부('항목 3 가격')
  (s) => {
    if (s.includes(BAR)) return `${nameOf(s)}\n${s.split(BAR)[0]}`;
    const last = [...s.matchAll(NUM)].pop();
    const head = last ? s.slice(0, last.index).trim() : "";
    return /\p{L}/u.test(head) ? head : "";
  },
  nameOf,
];

/** 이름이 서로 다른 항목은 이름만 바뀐 것이 아니면 짝이 아니다(라떼를 지우고 모카를 더한 것을 '라떼 → 모카'라고 하지 않는다) */
function sameThing(a: string, b: string, x = nameOf(a), y = nameOf(b)): boolean {
  return !x || !y || x === y || a.replace(x, "") === b.replace(y, "");
}

/** 지운 줄과 추가한 줄의 짝. 이름이 같은 줄부터 자리와 상관없이 짝짓고, 남은 것은 순서를 지켜 비슷한 줄끼리 */
function match(dels: string[], adds: string[]): Map<number, number> {
  const pairs = new Map<number, number>(); // 추가한 줄 → 지운 줄
  let D = dels.map((_, i) => i);
  let A = adds.map((_, j) => j);
  const link = (i: number, j: number) => pairs.set(j, i);
  const rest = () => {
    const used = new Set(pairs.values());
    D = D.filter((i) => !used.has(i));
    A = A.filter((j) => !pairs.has(j));
  };
  for (const key of KEYS) {
    const only = (idx: number[], of: string[]) => {
      const seen = new Map<string, number>(); // 두 번 나온 열쇠는 -1
      for (const i of idx) {
        const k = key(of[i]);
        if (k) seen.set(k, seen.has(k) ? -1 : i);
      }
      return seen;
    };
    const right = only(A, adds);
    for (const [k, i] of only(D, dels)) {
      const j = right.get(k) ?? -1;
      if (i >= 0 && j >= 0) link(i, j);
    }
    rest();
  }

  const [n, m] = [D.length, A.length];
  if (n * m > PAIRS_MAX) {
    // 다 견주기엔 많다. 줄 수가 같을 때만 같은 자리끼리 보고, 아니면 짝짓지 않는다(틀린 짝보다 추가·삭제가 낫다)
    if (n === m) D.forEach((i, k) => sameThing(dels[i], adds[A[k]]) && alike(dels[i], adds[A[k]], grams(dels[i]), grams(adds[A[k]])) >= 0.6 && link(i, A[k]));
  } else if (n && m) {
    const gd = D.map((i) => grams(dels[i]));
    const ga = A.map((j) => grams(adds[j]));
    const best = Array.from({ length: n + 1 }, () => new Float64Array(m + 1));
    // 어중간한 짝 둘이 맞는 짝 하나를 이기지 않게 넘은 만큼만 센다
    const nd = D.map((i) => nameOf(dels[i]));
    const na = A.map((j) => nameOf(adds[j]));
    const score = D.map((i, x) => A.map((j, y) => (sameThing(dels[i], adds[j], nd[x], na[y]) ? alike(dels[i], adds[j], gd[x], ga[y]) - ALIKE : -1)));
    for (let x = n - 1; x >= 0; x--)
      for (let y = m - 1; y >= 0; y--) best[x][y] = Math.max(best[x + 1][y], best[x][y + 1], score[x][y] >= 0 ? score[x][y] + best[x + 1][y + 1] : 0);
    for (let x = 0, y = 0; x < n && y < m; ) {
      if (score[x][y] >= 0 && best[x][y] === score[x][y] + best[x + 1][y + 1]) link(D[x++], A[y++]);
      else if (best[x][y] === best[x + 1][y]) x++;
      else y++;
    }
  }
  rest();

  // 짝지은 줄 사이에 하나씩만 남았으면 그 문장을 새로 쓴 것이다
  const gaps = new Map<number, { d: number[]; a: number[] }>();
  const gap = (at: number) => gaps.get(at) ?? gaps.set(at, { d: [], a: [] }).get(at)!;
  const spot = places(dels.length, pairs);
  for (const i of D) gap(spot[i]).d.push(i);
  let last = -1;
  for (let j = 0; j < adds.length; j++) {
    if (pairs.has(j)) last = j;
    else gap(last).a.push(j);
  }
  for (const { d, a } of gaps.values()) if (d.length === 1 && a.length === 1 && sameThing(dels[d[0]], adds[a[0]])) link(d[0], a[0]);
  return pairs;
}

/** 지운 줄마다 지금 글의 어느 줄 뒤에 있었는지(앞에 짝이 없으면 -1) */
function places(n: number, pairs: Map<number, number>): number[] {
  const to = new Map([...pairs].map(([j, i]) => [i, j]));
  let last = -1;
  return Array.from({ length: n }, (_, i) => (last = to.get(i) ?? last));
}

// 숫자는 단위까지 한 낱말로 본다: '3,800원', '9시부터'
const words = (s: string) => s.match(/\s+|\d+(?:[.,:]\d+)*\p{L}*|\p{L}[\p{L}\p{M}\p{N}]*|./gsu) ?? [];

/** 두 글의 낱말 비교. 바뀐 자리 사이가 빈칸·문장 부호뿐이면 한 자리로 합친다. 너무 길면 null */
function wordDiff(before: string, after: string): Piece[] | null {
  let a: string[] = words(before);
  let b: string[] = words(after);
  // 앞뒤로 같은 낱말은 견줄 것이 없다. 긴 문단에서 표가 커지지 않게 먼저 걷는다
  let head = 0;
  while (head < a.length && head < b.length && a[head] === b[head]) head++;
  let tail = 0;
  while (tail < a.length - head && tail < b.length - head && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
  const front = a.slice(0, head).join("");
  const back = a.slice(a.length - tail).join("");
  a = a.slice(head, a.length - tail);
  b = b.slice(head, b.length - tail);
  if (a.length * b.length > TOKENS_MAX) return null;
  const len = Array.from({ length: a.length + 1 }, () => new Uint16Array(b.length + 1));
  for (let i = a.length - 1; i >= 0; i--)
    for (let j = b.length - 1; j >= 0; j--) len[i][j] = a[i] === b[j] ? len[i + 1][j + 1] + 1 : Math.max(len[i + 1][j], len[i][j + 1]);
  // [같은 글, 지운 글, 추가한 글] 을 번갈아 모은다
  const groups: { same: string; del: string; add: string }[] = [{ same: front, del: "", add: "" }];
  for (let i = 0, j = 0; i < a.length || j < b.length; ) {
    let g = groups[groups.length - 1];
    if (i < a.length && j < b.length && a[i] === b[j]) {
      if (g.del || g.add) groups.push((g = { same: "", del: "", add: "" }));
      g.same += a[i++];
      j++;
    } else if (j >= b.length || (i < a.length && len[i + 1][j] >= len[i][j + 1])) g.del += a[i++];
    else g.add += b[j++];
  }
  if (back) groups.push({ same: back, del: "", add: "" });
  const merged: typeof groups = [];
  for (const g of groups) {
    const prev = merged[merged.length - 1];
    if (prev && (prev.del || prev.add) && (g.del || g.add) && !/[\p{L}\p{N}]/u.test(g.same)) {
      prev.del += g.same + g.del;
      prev.add += g.same + g.add;
    } else merged.push({ ...g });
  }
  return merged.flatMap((g) =>
    [{ op: "same", text: g.same } as Piece, { op: "del", text: g.del } as Piece, { op: "add", text: g.add } as Piece].filter((p) => p.text),
  );
}

/** 긴 전·지금 글을 처음 달라지는 자리부터 보인다. 앞만 잘라 보이면 둘이 똑같아 보인다 */
function clip(before: string, after: string): [string, string] {
  if (before.length <= TEXT_MAX && after.length <= TEXT_MAX) return [before, after];
  let k = 0;
  while (k < before.length && before[k] === after[k]) k++;
  const word = before.lastIndexOf(" ", k - 28) + 1;
  const from = k <= 60 ? 0 : word > k - 90 ? word : k - 28;
  const cut = (s: string) => (from ? `…${cap(s.slice(from))}` : cap(s));
  return [cut(before), cut(after)];
}

const cap = (s: string) => (s.length > TEXT_MAX ? `${s.slice(0, TEXT_MAX)}…` : s);

/** 바뀐 자리에서 먼 글은 줄인다. 낱말 가운데에서 자르지 않는다 */
function trimSame(pieces: Piece[], row = false): Piece[] {
  const head = (s: string) => s.slice(0, 28).replace(/\S*$/, "") || s.slice(0, 28);
  const tail = (s: string) => s.slice(-28).replace(/^\S*/, "") || s.slice(-28);
  return pieces.map((p, i) => {
    if (p.op === "del" && pieces[i + 1]?.op === "add") return { ...p, text: clip(p.text, pieces[i + 1].text)[0] };
    if (p.op === "add" && pieces[i - 1]?.op === "del") return { ...p, text: clip(pieces[i - 1].text, p.text)[1] };
    if (p.op !== "same") return { ...p, text: cap(p.text) };
    const first = i === 0 && !row; // 표는 첫 칸이 무엇인지 알려 주니 앞을 남긴다
    const last = i === pieces.length - 1;
    if (p.text.length <= (first || last ? 36 : 64)) return p;
    return { op: "same", text: first ? `…${tail(p.text)}` : last ? `${head(p.text)}…` : `${head(p.text)}…${tail(p.text)}` };
  });
}

function apart(before: string, after: string): Spot {
  const [a, b] = clip(before, after);
  return { kind: "mod", before: a, after: b };
}

/** 표의 한 줄: 같은 자리의 칸끼리 견준다. 칸이 끼어들어 줄줄이 밀렸으면 null */
function cellDiff(before: string, after: string): Piece[] | null {
  const [a, b] = [before.split(BAR), after.split(BAR)];
  const n = Math.max(a.length, b.length);
  if (n < 2) return null;
  const changed = Array.from({ length: n }, (_, i) => (a[i] ?? "") !== (b[i] ?? ""));
  if (a.length !== b.length && changed.filter(Boolean).length > 2) return null;
  const out: Piece[] = [];
  const put = (op: Piece["op"], text: string) => {
    const last = out[out.length - 1];
    if (last?.op === op && op === "same") last.text += text;
    else if (text) out.push({ op, text });
  };
  changed.forEach((c, i) => {
    if (i) put("same", BAR);
    const long = c && Math.max(a[i]?.length ?? 0, b[i]?.length ?? 0) > SHORT ? mix(a[i] ?? "", b[i] ?? "") : null;
    if (!c) put("same", a[i] ?? "");
    else if (long) for (const p of long) put(p.op, p.text);
    else {
      put("del", a[i] ?? "");
      put("add", b[i] ?? "");
    }
  });
  return out;
}

/** 한 글 안에 바뀐 말만 표시한 것. 거의 새로 쓴 글이면 null */
function mix(before: string, after: string): Piece[] | null {
  const pieces = wordDiff(before, after);
  const most = Math.max(before.length, after.length);
  const same = (pieces ?? []).reduce((n, p) => n + (p.op === "same" ? p.text.trim().length : 0), 0) / most;
  const places = (pieces ?? []).filter((p, i, all) => p.op !== "same" && (i === 0 || all[i - 1].op === "same")).length;
  const oneWay = !!pieces && same > 0 && !(pieces.some((p) => p.op === "del") && pieces.some((p) => p.op === "add"));
  const short = most <= SHORT;
  if (pieces && (same >= 0.4 || oneWay || (same >= 0.3 && (places <= 2 || most > TEXT_MAX)) || (short && places <= 2))) return pieces;
  return short ? [{ op: "del", text: before }, { op: "add", text: after }] : null;
}

function change(before: string, after: string): Spot {
  const row = cellDiff(before, after);
  const pieces = row ?? mix(before, after);
  return pieces ? { kind: "mod", pieces: trimSame(pieces, !!row) } : apart(before, after);
}

type Row = {
  said: string;
  link: string;
  rest: string;
  /** 새로 넣거나 지운 줄일 때, 보여 준 글 말고 알려야 할 것(스크립트·누를 때 하는 일·코드)이 있는지 */
  more: boolean;
};

/** 글을 감싸기만 하는 태그. 여기 맞지 않는 태그(script·onclick 등)가 남으면 알린다.
 *  속성 앞 빈칸은 꼭 있어야 한다: `links()` 도 빈칸 뒤의 속성만 읽어서, 붙여 쓴 `class="b"href="…"` 는 주소를 못 보여 준다 */
const PLAIN = / (?:class|id|lang|type|width|height)="[^"{}<>]*"/.source;
const LINKED = / (?:href|src|alt|title|placeholder|value)="[^"{}<>]*"/.source;
const WRAP = new RegExp(`</?(?!(?:script|style|iframe|object|embed|link|meta|base|form)\\b)[a-z][a-z0-9-]*(?:${PLAIN})* ?/?>`, "gi");
const LINK_WRAP = new RegExp(`<(?:a|img|source|video|audio|input|textarea|button)(?:${PLAIN}|${LINKED})* ?/?>`, "gi");

function hides(line: string, told: string, rest: string, sort: FileSort): boolean {
  if (sort === "table") return false;
  if (sort === "text") return /\p{L}/u.test(rest); // 목록 번호는 세지 않는다
  if (sort !== "page") return rest !== "";
  const left = squeeze(line).replace(LINK_WRAP, " ").replace(WRAP, " ");
  return /[<>]/.test(left) || leftover(visible(entities(left)), told, true) !== "";
}

/** 걷어 낸 것(태그 속성, 번호, 계산 기호 등). 보여 준 글 말고도 바뀐 것이 있는지 본다.
 *  코드는 기호와 순서도 뜻이 있어 그대로 두고, 나머지는 글자·숫자만 본다 */
function leftover(line: string, told: string, code: boolean): string {
  const have = new Map<string, number>();
  for (const w of words(told)) have.set(w, (have.get(w) ?? 0) + 1);
  const left = words(line).filter((w) => {
    if (code ? /^[\s"'`,]*$/.test(w) : !/[\p{L}\p{N}]/u.test(w)) return false;
    const n = have.get(w) ?? 0;
    if (n) have.set(w, n - 1);
    return !n;
  });
  return (code ? left : left.sort()).join(" ");
}

function read(line: string, sort: FileSort): Row {
  const said = visible(shown(line, sort));
  const link = visible(links(squeeze(line), sort));
  const told = `${said} ${link}`;
  const rest = leftover(visible(entities(line)), told, sort === "code" || (sort === "page" && !/^\s*</.test(line)));
  // 글이 없는 줄(사진만 있는 줄)은 링크·사진이 곧 보여 줄 글이다
  return { said: said || link, link: said ? link : "", rest, more: hides(line, told, rest, sort) };
}

/** 파일 하나의 바뀐 곳. 글로 보여 줄 수 없는 바뀜은 버리지 않고 센다:
 *  `quiet` 는 태그·코드·글머리표처럼 글이 아닌 것, `unread` 는 너무 길거나 비교가 잘려 풀지 못한 줄.
 *  `cut` 이면 끝 묶음은 추가한 줄이 다 오지 않았을 수 있어, 짝 없는 줄을 '삭제'라고 말하지 않는다 */
export function findSpots(path: string, hunks: DiffLine[][], cut = false): { spots: Spot[]; quiet: number; unread: number } {
  const sort = sortOf(path);
  const spots: Spot[] = [];
  let quiet = 0;
  let unread = 0;

  function run(dels: string[], adds: string[], torn = false) {
    unread += [...dels, ...adds].filter((l) => l.length > LINE_MAX[sort]).length;
    const rows = (lines: string[]) => lines.filter((l) => l.trim() && l.length <= LINE_MAX[sort]).map((l) => read(l, sort));
    const [d, a] = [rows(dels), rows(adds)];
    const [D, A] = [d.filter((r) => r.said), a.filter((r) => r.said)];
    quiet += Math.max(d.length - D.length, a.length - A.length);
    const pair = (x: Row, y: Row) => {
      if (x.said !== y.said) spots.push(change(x.said, y.said));
      if (x.link !== y.link) spots.push(x.link && y.link ? change(x.link, y.link) : { kind: x.link ? "del" : "add", text: cap(x.link || y.link) });
      if (x.rest !== y.rest || (x.said === y.said && x.link === y.link)) quiet++;
    };
    const alone = (kind: "add" | "del", r: Row) => {
      if (torn) return void unread++;
      for (const text of [r.said, r.link]) if (text) spots.push({ kind, text: cap(text) });
      if (r.more) quiet++;
    };
    const pairs = match(D.map((r) => r.said), A.map((r) => r.said));
    const paired = new Set(pairs.values());
    const spot = places(D.length, pairs);
    const gone = (at: number) => D.forEach((r, i) => !paired.has(i) && spot[i] === at && alone("del", r));
    const after = new Set(spot);
    if (after.has(-1)) gone(-1);
    A.forEach((r, j) => {
      const i = pairs.get(j);
      if (i === undefined) alone("add", r);
      else pair(D[i], r);
      if (i !== undefined && after.has(j)) gone(j);
    });
  }

  hunks.forEach((hunk, h) => {
    let dels: string[] = [];
    let adds: string[] = [];
    for (const l of hunk) {
      if (l.op === "del") dels.push(l.text);
      else if (l.op === "add") adds.push(l.text);
      else {
        run(dels, adds);
        [dels, adds] = [[], []];
      }
    }
    run(dels, adds, cut && h === hunks.length - 1);
  });
  return { spots, quiet, unread };
}
