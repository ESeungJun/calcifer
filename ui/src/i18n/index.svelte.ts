// 화면 언어(이슈 246). 한국어 문장 자체를 키로 쓴다(gettext 방식).
// - 화면 코드는 한국어 문장을 t("…") 로 감싼다. 한국어일 때는 그대로, 다른 언어면 사전에서 찾아 바꾼다.
// - 값이 들어가는 자리는 {이름} 으로 쓰고 t("파일 {n}개", { n }) 처럼 넘긴다. 문장을 + 로 잇지 않는다(어순이 언어마다 달라서).
// - 모듈에 미리 적어 두는 목록(메뉴 이름 등)은 tk("…") 로 표시만 하고, 그릴 때 t(값) 으로 바꾼다.
//   언어를 바꾸면 다시 켜지 않아도 바뀌어야 해서, 불러올 때 한 번 바꿔 두면 안 된다.
// - 우리말은 같은데 영어가 갈리는 말은 뒤에 ##쓰임 을 붙인다: t("수정##상태"). 한국어 화면에는 ## 앞만 보인다.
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

// 켤 때 설정(ui.json)을 읽기 전에도 지난번 언어로 그리려고 마지막 언어를 이 기기에 적어 둔다(코드 리뷰)
const LAST = "calcifer.lang";
function lastLang(): Lang {
  try {
    const v = globalThis.localStorage?.getItem(LAST);
    return v === "en" ? "en" : "ko";
  } catch {
    return "ko";
  }
}
const state = $state<{ lang: Lang }>({ lang: lastLang() });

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
  try {
    globalThis.localStorage?.setItem(LAST, l);
  } catch {
    /* 저장소를 못 쓰면 다음에 켤 때 한국어로 시작했다가 설정을 읽고 바뀐다 */
  }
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
    const d = dicts[l];
    const e = Object.hasOwn(d, text) ? d[text] : undefined;
    if (typeof e === "string") out = e;
    else if (e) out = vars?.n === 1 ? e[0] : e[1];
  }
  if (out === text) out = out.replace(/##[^#]+$/, "");
  return vars ? fill(out, vars) : out;
}

function fill(s: string, vars: Record<string, string | number>): string {
  return s.replace(/\{(\w+)\}/g, (m, k: string) => (Object.hasOwn(vars, k) ? String(vars[k]) : m));
}

/** 시험용: 사전 내용 */
export function dictFor(l: Exclude<Lang, "ko">): Dict {
  return dicts[l];
}
