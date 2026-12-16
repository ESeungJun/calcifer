// 큰 일을 나눠 여러 AI 에게 맡기기(이슈 145). AI 답의 '## 나눠 맡길 일' 목록을 계획 카드로 읽는다.

export type Part = { title: string; task: string };

/** 한 번에 나눠 맡길 수 있는 일 수(Rust workspace::MAX_PARTS 와 같음) */
export const MAX_PARTS = 4;

/** 입력창에 붙이는 나누기 부탁. 답의 형식을 정해 계획 카드로 읽을 수 있게 한다 */
export const ASK_SPLIT =
  // i18n-ok: AI 에게 보내는 지시. 답 제목(## 나눠 맡길 일)을 HEAD 정규식으로 읽어서 옮기면 계획 카드가 깨진다
  "위 일을 서로 겹치지 않게, 동시에 따로 할 수 있는 2~4개로 나눠 주세요. 파일은 바꾸지 말고 계획만 답해 주세요. '## 나눠 맡길 일' 제목 아래 '1. 짧은 이름: 그 부분에서 할 일' 꼴의 번호 목록으로 써 주세요.";

const HEAD = /^#{1,4}\s*(\*\*)?\s*나눠\s*맡길\s*일/;
const ITEM = /^\s*(?:\d+[.)]|[-*])\s+(.+)$/;

/** 목록 줄 하나를 이름과 할 일로. '이름: 할 일', '**이름** — 할 일', '이름 - 할 일' 을 받는다 */
function partOf(line: string): Part | null {
  const t = line.trim();
  const bold = t.match(/^\*\*(.+?)\*\*\s*[:：—–-]?\s*(.*)$/);
  if (bold) return bold[2] ? { title: bold[1].trim(), task: bold[2].trim() } : null;
  const m = t.match(/^(.{1,40}?)\s*(?:[:：]|\s[—–-]\s)\s*(.+)$/);
  return m ? { title: m[1].trim(), task: m[2].trim() } : null;
}

/** 폴더마다 맡길 일(이슈 178): '## 폴더별로 맡길 일' 아래 '1. 폴더 이름: 할 일' */
const ROUTE_HEAD = /^#{1,4}\s*(\*\*)?\s*폴더\s*별로\s*맡길\s*일/;

/** 답에서 폴더마다 맡길 일을 읽는다(title 이 폴더 이름). 한 폴더여도 읽는다 */
export function parseRoute(body: string): Part[] {
  return readList(body, ROUTE_HEAD, MAX_PARTS + 1);
}

/** 답(마크다운)에서 나눈 일을 읽는다. 제목 아래 목록만 보고, 코드 블록은 건너뛴다. 2개보다 적으면 빈 목록 */
export function parseSplit(body: string): Part[] {
  const out = readList(body, HEAD, MAX_PARTS);
  return out.length >= 2 ? out : [];
}

function readList(body: string, head: RegExp, max: number): Part[] {
  const out: Part[] = [];
  let inCode = false;
  let on = false;
  for (const line of body.split("\n")) {
    if (/^\s*```/.test(line)) {
      inCode = !inCode;
      continue;
    }
    if (inCode) continue;
    if (/^#{1,6}\s/.test(line)) {
      if (on) break;
      on = head.test(line);
      continue;
    }
    if (!on) continue;
    const m = line.match(ITEM);
    if (!m) continue;
    const p = partOf(m[1]);
    if (p && !out.some((o) => o.title === p.title)) out.push(p);
    if (out.length >= max) break;
  }
  return out;
}
