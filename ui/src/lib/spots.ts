// 바뀐 곳 찾기(이슈 443): 엔진이 준 줄 비교를 '아메리카노 3,800원 → 4,000원'처럼 읽을 수 있는 말로 바꾼다.
// 화면을 모르는 순수 함수다. 글로 보여 줄 수 없는 바뀜(색·태그·코드)은 버리지 않고 `quiet` 로 세어 알린다.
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
  ["table", /\.(csv|tsv)$/i],
];
export const sortOf = (path: string): FileSort => SORTS.find(([, re]) => re.test(path))?.[0] ?? "text";

/** 이보다 긴 줄(압축한 코드 등)은 글로 풀지 않는다 */
const LINE_MAX = 5000;
/** 비슷하다고 보고 짝짓는 값. 낮으면 남남인 줄이 한 짝이 된다 */
const ALIKE = 0.35;
/** 짝짓기·낱말 맞추기 계산 한도 */
const PAIRS_MAX = 10_000;
const TOKENS_MAX = 4_000_000;
/** 이보다 짧으면 많이 바뀌었어도 한 줄로 잇는다 */
const SHORT = 20;
const TEXT_MAX = 400;

const squeeze = (s: string) => s.replace(/\s+/g, " ").trim();

function entities(s: string): string {
  const named: Record<string, string> = { lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " ", amp: "&" };
  return s.replace(/&(?:#(\d{1,7})|#x([\da-f]{1,6})|([a-z]+));/gi, (all, dec, hex, name) => {
    if (name) return named[name.toLowerCase()] ?? all;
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
  return [...out, cell].join(" ");
}

/** 코드 줄에서 사람이 읽는 글: 한글처럼 ASCII 가 아닌 글자가 든 따옴표 글과 태그 사이 글. 있으면 옆의 숫자 값도 */
function literals(line: string): string {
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
  return words ? found.join(" ").replace(/<[^>]*>/g, " ") : "";
}

/** 줄 하나에서 화면이나 문서로 읽히는 글. 없으면 "" */
export function shown(line: string, sort: FileSort): string {
  if (line.length > LINE_MAX || !line.trim()) return "";
  if (sort === "style") return "";
  if (sort === "code") return squeeze(literals(line));
  if (sort === "table") return squeeze(cells(line, line.includes("\t") ? "\t" : ","));
  if (sort === "data") {
    const s = squeeze(entities(line.replace(/<[^>]*>/g, " ")).replace(/["{}[\]]/g, " ").replace(/,\s*$/, ""));
    return /[\p{L}\p{N}]/u.test(s) ? s.replace(/\s+([:,])/g, "$1") : "";
  }
  if (sort === "page") {
    // 태그로 시작하지 않는 줄은 <script>·<style> 안이거나 태그의 이어진 줄일 수 있다. `&amp;` 의 ; 은 코드가 아니다
    const inner = !/^\s*</.test(line);
    if (inner && (/[{};]\s*$|=>|^\s*(\/\/|\/\*|\*|@)|\b(const|let|var|function|return)\s/.test(entities(line)) || /^\s*[\w:@-]+="[^"]*"\s*\/?>?\s*$/.test(line)))
      return squeeze(literals(line));
    return squeeze(
      entities(
        line
          .replace(/<!--.*?(-->|$)/g, " ")
          .replace(/<(script|style)\b.*?(<\/\1>|$)/gi, " ")
          .replace(/^[^<>]*="[^<>]*>/, " ") // 앞줄에서 시작한 태그의 끝
          .replace(/<[^>]*(>|$)/g, " "),
      ),
    );
  }
  let s = line.trim();
  if (/^[|:\s*_=-]+$/.test(s)) return ""; // 표 구분선·가로선
  s = s.replace(/^(?:(?:#{1,6}|[-*+•]|\d+[.)])\s+|>\s?)+/, "");
  if (/^\|.*\|$/.test(s)) s = s.slice(1, -1).replace(/\|/g, " ");
  s = s.replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/\*\*|__|`/g, "");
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
  for (const [g, n] of ga) both += Math.min(n, gb.get(g) ?? 0);
  const all = a.length + b.length - 2;
  return all > 0 ? (2 * both) / all : 0;
}

/** 지운 줄과 추가한 줄의 짝(순서는 지키고, 비슷한 정도의 합이 가장 큰 것) */
function match(dels: string[], adds: string[]): [number, number][] {
  const n = dels.length;
  const m = adds.length;
  if (!n || !m) return [];
  if (n * m > PAIRS_MAX) return dels.slice(0, m).flatMap((d, i) => (alike(d, adds[i], grams(d), grams(adds[i])) >= ALIKE ? [[i, i] as [number, number]] : []));
  const gd = dels.map(grams);
  const ga = adds.map(grams);
  const best = Array.from({ length: n + 1 }, () => new Float64Array(m + 1));
  const score = dels.map((d, i) => adds.map((a, j) => alike(d, a, gd[i], ga[j])));
  for (let i = n - 1; i >= 0; i--)
    for (let j = m - 1; j >= 0; j--)
      best[i][j] = Math.max(best[i + 1][j], best[i][j + 1], score[i][j] >= ALIKE ? score[i][j] + best[i + 1][j + 1] : 0);
  const out: [number, number][] = [];
  for (let i = 0, j = 0; i < n && j < m; ) {
    if (score[i][j] >= ALIKE && best[i][j] === score[i][j] + best[i + 1][j + 1]) out.push([i++, j++]);
    else if (best[i][j] === best[i + 1][j]) i++;
    else j++;
  }
  return out;
}

// 숫자는 단위까지 한 낱말로 본다: '3,800원', '9시부터'
const words = (s: string) => s.match(/\s+|\d+(?:[.,:]\d+)*\p{L}*|\p{L}[\p{L}\p{M}\p{N}]*|./gsu) ?? [];

/** 두 글의 낱말 비교. 바뀐 자리 사이가 빈칸·문장 부호뿐이면 한 자리로 합친다. 너무 길면 null */
function wordDiff(before: string, after: string): Piece[] | null {
  let a = words(before);
  let b = words(after);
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

const cap = (s: string) => (s.length > TEXT_MAX ? `${s.slice(0, TEXT_MAX)}…` : s);

/** 바뀐 자리에서 먼 글은 줄인다. 낱말 가운데에서 자르지 않는다 */
function trimSame(pieces: Piece[]): Piece[] {
  const head = (s: string) => s.slice(0, 28).replace(/\S*$/, "") || s.slice(0, 28);
  const tail = (s: string) => s.slice(-28).replace(/^\S*/, "") || s.slice(-28);
  return pieces.map((p, i) => {
    if (p.op !== "same") return { ...p, text: cap(p.text) };
    const first = i === 0;
    const last = i === pieces.length - 1;
    if (p.text.length <= (first || last ? 36 : 64)) return p;
    return { op: "same", text: first ? `…${tail(p.text)}` : last ? `${head(p.text)}…` : `${head(p.text)}…${tail(p.text)}` };
  });
}

/** 전과 지금을 따로 보일 때: 긴 글은 처음 달라지는 자리부터. 앞만 잘라 보이면 둘이 똑같아 보인다 */
function apart(before: string, after: string): Spot {
  let k = 0;
  if (before.length > TEXT_MAX || after.length > TEXT_MAX) while (k < before.length && before[k] === after[k]) k++;
  const from = k > 60 ? before.lastIndexOf(" ", k - 28) + 1 : 0;
  const cut = (s: string) => (from ? `…${cap(s.slice(from))}` : cap(s));
  return { kind: "mod", before: cut(before), after: cut(after) };
}

function change(before: string, after: string): Spot {
  const pieces = wordDiff(before, after);
  const same = pieces?.filter((p) => p.op === "same").reduce((n, p) => n + p.text.trim().length, 0) ?? 0;
  const places = pieces?.filter((p, i) => p.op !== "same" && (i === 0 || pieces[i - 1].op === "same")).length ?? 0;
  const oneWay = !!pieces && (!pieces.some((p) => p.op === "del") || !pieces.some((p) => p.op === "add"));
  const long = Math.max(before.length, after.length) > TEXT_MAX;
  const short = before.length <= SHORT && after.length <= SHORT;
  if (pieces && (places <= 2 || long) && (short || (oneWay && same > 0) || same >= 0.3 * Math.max(before.length, after.length))) return { kind: "mod", pieces: trimSame(pieces) };
  if (short) return { kind: "mod", pieces: [{ op: "del", text: before }, { op: "add", text: after }] };
  return apart(before, after);
}

/** 파일 하나의 바뀐 곳. `quiet` 는 글로 보여 줄 수 없어 뺀 곳의 수(색·태그·코드·글머리표) */
export function findSpots(path: string, hunks: DiffLine[][]): { spots: Spot[]; quiet: number } {
  const sort = sortOf(path);
  const spots: Spot[] = [];
  let quiet = 0;

  function run(dels: string[], adds: string[]) {
    const read = (lines: string[]) => lines.filter((l) => l.trim()).map((l) => shown(l, sort));
    const [d, a] = [read(dels), read(adds)];
    const [D, A] = [d.filter(Boolean), a.filter(Boolean)];
    quiet += Math.max(d.length - D.length, a.length - A.length);
    let [i, j] = [0, 0];
    for (const [x, y] of [...match(D, A), [D.length, A.length]]) {
      const [gone, came] = [D.slice(i, x), A.slice(j, y)];
      if (gone.length === 1 && came.length === 1) spots.push(change(gone[0], came[0]));
      else {
        for (const text of gone) spots.push({ kind: "del", text: cap(text) });
        for (const text of came) spots.push({ kind: "add", text: cap(text) });
      }
      if (x < D.length && y < A.length) {
        if (D[x] === A[y]) quiet++;
        else spots.push(change(D[x], A[y]));
      }
      [i, j] = [x + 1, y + 1];
    }
  }

  for (const hunk of hunks) {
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
    run(dels, adds);
  }
  return { spots, quiet };
}
