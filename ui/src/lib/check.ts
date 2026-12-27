// 안전 점검 카드(이슈 149·482)가 보일 것을 정한다: 누가 점검했는지, 고칠 것마다 두 AI 의 의견이 같은지, 무엇을 새 요청으로 보낼지.
import type { By, Opinion, View } from "../app";
import { t } from "../i18n/index.svelte";

export type Pick = "fix" | "keep";
export type Dispute = { fix: string; why: string };
export type Sorted = {
  /** 두 AI 가 모두 고치자고 한 것 */
  same: string[];
  /** 만든 AI 가 답하지 않아 점검한 AI 만 말한 것 */
  only: string[];
  /** 만든 AI 가 반대한 것 */
  split: Dispute[];
};

/** 점검 결과 카드 자료. turns.ts 가 점검 보고서에 만든 AI 와 점검한 AI 를 붙인다 */
export type Review = View & {
  by?: By | null;
  maker?: string;
  /** 요청의 판 수. 같은 자리에 다시 보낸 뒤 앞 판에서 고른 값이 붙지 않게 한다 */
  version?: number;
};

export function sorted(v: Review): Sorted {
  const out: Sorted = { same: [], only: [], split: [] };
  (v.fixes ?? []).forEach((fix, i) => {
    const said = v.opinion?.views.find((x) => x.fix === i);
    if (!said) out.only.push(fix);
    else if (said.agree) out.same.push(fix);
    else out.split.push({ fix, why: said.why });
  });
  return out;
}

const list = (items: string[]) => items.map((f) => `- ${f}`).join("\n");

/** 고쳐 달라는 새 요청. 그대로 두기로 한 것을 함께 적어 다음 점검이 같은 말을 되풀이하지 않게 한다 */
export function fixRequest(fixes: string[], keeps: string[] = []): string {
  const ask = t("검토에서 나온 것을 수정해 줘.\n{list}", { list: list(fixes) });
  return keeps.length ? `${ask}\n\n${t("그대로 둘 것:\n{list}", { list: list(keeps) })}` : ask;
}

/** 지난 차례: 다음 요청 글에서 무엇을 골랐는지 읽는다. 점검에서 보낸 요청이 아니면 null */
export function chosen(v: Review, next: string | undefined): Record<string, Pick> | null {
  const lines = (next ?? "").split("\n");
  const out: Record<string, Pick> = {};
  let found = false;
  // 보낸 목록이 먼저, 그대로 둘 것이 빈 줄 뒤에 온다
  const gap = lines.indexOf("");
  for (const f of v.fixes ?? []) {
    const at = lines.indexOf(`- ${f}`);
    if (at < 0) continue;
    found = true;
    out[f] = gap >= 0 && at > gap ? "keep" : "fix";
  }
  return found ? out : null;
}

/** 누가 점검했는지 한 줄. 이 기능 전의 기록이면 빈 글. live: 아직 도는 차례(의견을 묻는 중일 수 있어 받지 못했다고 하지 않는다) */
export function whoChecked(v: Review, live = false): string {
  const by = v.by;
  if (!by) return "";
  const ai = by.service;
  const maker = v.maker || v.opinion?.service || ai;
  if (by.taken) return t("{ai} 가 이어받아 점검했어요.", { ai });
  const i = by.instead;
  if (i) {
    const say = { ai: i.service, maker: ai };
    switch (i.why) {
      case "policy": return t("관리자 정책으로 {ai} 를 쓸 수 없어서, 파일을 만든 {maker} 가 대신 점검했어요.", say);
      case "used": return t("{ai} 사용량을 다 써서, 파일을 만든 {maker} 가 대신 점검했어요.", say);
      case "gone": return t("{ai} 연결이 끊겨서, 파일을 만든 {maker} 가 대신 점검했어요.", say);
      case "failed": return t("{ai} 가 점검을 끝내지 못해서, 파일을 만든 {maker} 가 대신 점검했어요.", say);
      case "address": return t("{ai} 를 따로 정한 주소로 쓰고 있어서, 파일을 만든 {maker} 가 점검했어요.", say);
      case "folder": return t("폴더에 {ai} 에게 주는 지침 파일이 있어서, 파일을 만든 {maker} 가 점검했어요.", say);
      case "secret": return t("기록에 남기지 않는 대화라 다른 AI 에 보내지 않고, {maker} 가 점검했어요.", say);
      default: return t("메신저로 맡겼거나 나눠 맡긴 일이라 다른 AI 에 보내지 않고, {maker} 가 점검했어요.", say);
    }
  }
  if (ai === maker) return t("파일을 만든 {ai} 가 점검도 했어요.", { ai });
  if (!v.fixes?.length || (live && !v.opinion)) return t("{ai} 가 점검했어요.", { ai });
  if (!v.opinion) return t("{ai} 가 점검했어요. {maker} 의 의견은 받지 못했어요.", { ai, maker });
  const s = sorted(v);
  return s.split.length || s.only.length
    ? t("{ai} 가 점검하고, 파일을 만든 {maker} 에게도 물어봤어요.", { ai, maker })
    : t("{ai} 가 점검했고, 파일을 만든 {maker} 도 같은 의견이에요.", { ai, maker });
}

/** live: 아직 도는 차례. 의견을 묻는 동안에는 고칠지 정해지지 않아 '확인할 것'이라고 한다 */
export function reviewTitle(v: Review, live = false): string {
  const { same, only, split } = sorted(v);
  // 카드에 다 싣지 못한 것도 센다: 위 변경 카드가 말하는 수와 같게
  const n = same.length + only.length + (v.fixes_left ?? 0);
  if (n && live && !v.opinion) return t("안전 점검 결과: 확인할 것 {n}건", { n });
  const m = split.length;
  if (n && m) return t("안전 점검 결과: 수정할 것 {n}건, 의견이 다른 것 {m}건", { n, m });
  if (m) return t("안전 점검 결과: 의견이 다른 것 {m}건", { m });
  return n ? t("안전 점검 결과: 수정할 것 {n}건", { n }) : t("안전 점검 결과");
}
