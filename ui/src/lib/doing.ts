// 작업 내역 한 줄 → 쉬운 말(이슈 483). 엔진이 보내는 작업 종류(engine.rs claude_activity 등)를 '무엇을 하는 중'으로 바꾼다.
// 파일 이름 뒤 조사(을·를)는 영문 이름에서 틀리기 쉬워 붙이지 않는다.
import type { Activity } from "../app";
import { t } from "../i18n/index.svelte";

const base = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
const firstLine = (s: string) => s.split("\n").find((l) => l.trim())?.trim() ?? "";
/** 엔진이 붙인 작은따옴표를 뗀 찾는 말 */
const bare = (s: string) => s.replace(/^'|'$/g, "");

type Kind = "read" | "find" | "write" | "edit" | "skill" | "web" | "run" | "link" | "agent" | "think" | "error" | "other";
// i18n-ok: 엔진이 보내는 작업 종류 이름. 옛 기록은 "수정"을 "고치기"로 저장했다(#357)
const KINDS: Record<string, Kind> = { 읽기: "read", 찾기: "find", 쓰기: "write", 수정: "edit", 고치기: "edit", 스킬: "skill", "웹 검색": "web", 명령: "run", 연결: "link", 에이전트: "agent", 생각: "think", 오류: "error" }; // i18n-ok: 위와 같음
const kindOf = (a: Activity): Kind => KINDS[a.kind] ?? "other";

/** 지금 하는 일 */
export function doing(a: Activity): string {
  const name = base(a.detail);
  switch (kindOf(a)) {
    case "read": return name ? t("{name} 읽는 중", { name }) : t("파일 읽는 중");
    case "find": return t("필요한 파일 찾는 중");
    case "write": return t("{name} 작성 중", { name });
    case "edit": return t("{name} 수정 중", { name });
    case "skill": return t("'{name}' 스킬 쓰는 중", { name: a.detail });
    case "web": return t("웹에서 '{q}' 찾는 중", { q: bare(a.detail) });
    case "run": return t("명령 실행 중");
    case "link": return linked(a.detail)[0];
    case "agent": return t("도우미에게 나눠 맡기는 중");
    case "think": return t("생각 중");
    default: return t("작업 중");
  }
}

function linked(detail: string): [string, string] {
  const [server, tool = ""] = detail.split(" ");
  if (server === "desktop") return /press|type|key/.test(tool) ? [t("앱 조작 중"), t("앱 조작함")] : [t("앱 화면 보는 중"), t("앱 화면 봄")];
  if (server === "browser") return /click|type|fill|press|select|navigate/.test(tool) ? [t("브라우저 조작 중"), t("브라우저 조작함")] : [t("브라우저 화면 보는 중"), t("브라우저 화면 봄")];
  return [t("{name} 쓰는 중", { name: server }), t("{name} 씀", { name: server })];
}

/** 끝난 일. 같은 종류가 n 번 이어졌으면 묶어서 센다 */
function did(a: Activity, n: number): string {
  const name = base(a.detail);
  switch (kindOf(a)) {
    case "read": return n > 1 ? t("파일 {n}개 읽음", { n }) : t("{name} 읽음", { name });
    case "find": return t("필요한 파일 찾아봄");
    case "write": return n > 1 ? t("파일 {n}개 작성함", { n }) : t("{name} 작성함", { name });
    case "edit": return n > 1 ? t("파일 {n}개 수정함", { n }) : t("{name} 수정함", { name });
    case "skill": return t("'{name}' 스킬 씀", { name: a.detail });
    case "web": return n > 1 ? t("웹에서 {n}번 찾아봄", { n }) : t("웹에서 '{q}' 찾아봄", { q: bare(a.detail) });
    case "run": return n > 1 ? t("명령 {n}번 실행함", { n }) : t("명령 실행함");
    case "link": return linked(a.detail)[1];
    case "agent": return n > 1 ? t("도우미 {n}명에게 나눠 맡김", { n }) : t("도우미에게 나눠 맡김");
    default: return "";
  }
}
const FILES: Kind[] = ["read", "write", "edit"];

/** 마지막 것(지금 하는 일)을 뺀 최근 일 몇 줄. 이어진 같은 일은 한 줄로 묶고, 같은 파일을 여러 번 고친 것은 한 번으로 센다 */
export function recent(all: Activity[], max = 3): string[] {
  const groups: { a: Activity; n: number; seen: Set<string> }[] = [];
  for (const a of all.slice(0, -1)) {
    const kind = kindOf(a);
    if (kind === "think" || kind === "error") continue;
    const last = groups[groups.length - 1];
    const same = last && kindOf(last.a) === kind && kind !== "skill" && (kind !== "link" || linked(last.a.detail)[1] === linked(a.detail)[1]);
    if (!same) groups.push({ a, n: 1, seen: new Set([a.detail]) });
    else if (!FILES.includes(kind) || !last.seen.has(a.detail)) {
      last.n++;
      last.seen.add(a.detail);
    }
  }
  return groups.map((g) => did(g.a, g.n)).filter(Boolean).slice(-max);
}

/** 첫 줄에서 꾸밈 기호를 벗긴 글. 요약된 생각은 '**제목**'·'# 제목' 줄로 시작하기도 한다 */
export const plainLine = (s: string) => firstLine(s).replace(/^#+\s*/, "").replace(/^\*\*(.*)\*\*$/, "$1").replace(/^[*_]+|[*_]+$/g, "");

/** 지금 하는 일 아래 보일 덧붙임: 생각의 첫 줄, 실행 중인 명령 */
export function aside(a: Activity): { text: string; code: boolean } | null {
  if (kindOf(a) === "run" && a.detail) return { text: firstLine(a.detail), code: true };
  if (kindOf(a) !== "think") return null;
  const line = plainLine(a.detail);
  return line ? { text: line, code: false } : null;
}
