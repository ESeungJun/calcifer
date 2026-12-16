// 화면 언어(이슈 246). 한국어 문장 자체를 키로 쓴다(gettext 방식).
// - 화면 코드는 한국어 문장을 t("…") 로 감싼다. 한국어일 때는 그대로, 다른 언어면 사전에서 찾아 바꾼다.
// - 값이 들어가는 자리는 {이름} 으로 쓰고 t("파일 {n}개", { n }) 처럼 넘긴다. 문장을 + 로 잇지 않는다(어순이 언어마다 달라서).
// - 모듈에 미리 적어 두는 목록(메뉴 이름 등)은 tk("…") 로 표시만 하고, 그릴 때 t(값) 으로 바꾼다.
//   언어를 바꾸면 다시 켜지 않아도 바뀌어야 해서, 불러올 때 한 번 바꿔 두면 안 된다.
// - 사전에 없는 문장은 한국어 그대로 보인다. 빠진 번역은 scripts/harness/check-i18n.sh 가 막는다.
import en from "./en";

export type Lang = "ko" | "en";
/** 고를 수 있는 언어. 이름은 그 언어로 쓴다(번역하지 않음) */
export const LANGS: readonly (readonly [Lang, string])[] = [
  ["ko", "한국어"],
  ["en", "English"],
];

/** 번역 한 칸. 배열이면 [하나일 때, 여럿일 때] 이고 vars.n 으로 고른다 */
export type Entry = string | readonly [string, string];
export type Dict = Record<string, Entry>;

const dicts: Record<Exclude<Lang, "ko">, Dict> = { en };

const state = $state<{ lang: Lang }>({ lang: "ko" });

/** 지금 화면 언어 */
export function lang(): Lang {
  return state.lang;
}

/** 저장된 설정이 없을 때: 컴퓨터 언어가 한국어면 한국어, 아니면 English */
export function systemLang(): Lang {
  const l = typeof navigator === "undefined" ? "ko" : (navigator.language ?? "ko");
  return l.toLowerCase().startsWith("ko") ? "ko" : "en";
}

export function isLang(v: unknown): v is Lang {
  return LANGS.some(([l]) => l === v);
}

export function setLang(l: Lang) {
  state.lang = l;
  if (typeof document !== "undefined") document.documentElement.lang = l;
}

/** 번역할 문장이라고 표시만 한다(그릴 때 t 로 바꾼다) */
export function tk<T extends string>(text: T): T {
  return text;
}

/** 지금 언어로 바꾼 문장. 사전에 없으면 한국어 그대로 */
export function t(text: string, vars?: Record<string, string | number>): string {
  const l = state.lang;
  let out = text;
  if (l !== "ko") {
    const e = dicts[l][text];
    if (typeof e === "string") out = e;
    else if (e) out = vars?.n === 1 ? e[0] : e[1];
  }
  return vars ? fill(out, vars) : out;
}

function fill(s: string, vars: Record<string, string | number>): string {
  return s.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m));
}

/** 시험용: 사전 내용 */
export function dictFor(l: Exclude<Lang, "ko">): Dict {
  return dicts[l];
}
