// 한도로 멈춘 일을 잇는 길(이슈 481). 한도 카드의 버튼과 '풀리면 …' 예약이 함께 쓴다.
// 무엇을 어떻게 이어 할지는 엔진이 정한다(`Conversation.resume`). 여기서는 고른 AI 로 보내기만 한다
import { api, type Conversation, type ServiceId, type View } from "../app";

/** 자동으로 넘기지 못한 까닭(Rust handoff::Why) */
export type Why = "used" | "gone" | "policy" | "same" | "secret" | "source" | "unknown" | "once" | "failed";

/** 한도 카드 본문. 이 기능 전의 기록에는 service·resets_at 만 있다 */
export type Limit = {
  service: ServiceId;
  account: string | null;
  at: number | null;
  /** 카드 고유값. 예약이 같은 카드인지 본다 */
  key: string;
  effort: string;
  failed: Why | null;
  /** 자동으로 넘기려던 AI */
  to: string;
  /** 요청이 온 곳(Rust handoff::Source) */
  source: "direct" | "schedule" | "messenger" | "kid";
};
export function limitOf(v: View): Limit {
  let j: Record<string, any> = {};
  try {
    j = JSON.parse(v.body) ?? {};
  } catch {
    // 못 읽는 기록이면 시각을 모르는 카드로 보인다
  }
  return {
    service: j.service ?? "Claude Code",
    account: j.account ?? null,
    at: typeof j.resets_at === "number" ? j.resets_at : null,
    key: j.card ?? v.body,
    effort: j.effort ?? "",
    failed: j.auto_failed ?? null,
    to: j.auto_to ?? "",
    source: j.source ?? "direct",
  };
}

/** 이어서 보낼 것. account 는 null 이면 지금 고른 계정, 빈 글자면 기본 계정 */
export type Carry = {
  card: number; key: string;
  service: ServiceId; account: string | null; model: string | null; label: string; effort: string;
};

/** 멈춘 일을 잇는다. 그사이 카드가 바뀌었거나 이미 이어받았으면 보내지 않고 false */
export async function carryOn(c: Conversation, job: Carry): Promise<boolean> {
  const card = c.messages.find((m) => m.kind === "limit" && m.index === job.card);
  if (!card || c.resume?.card !== job.card) return false;
  const lim = limitOf(card);
  if (lim.key !== job.key) return false;
  const ai = { service: job.service, model: job.model, model_label: job.label, effort: job.effort, account: job.account };
  const mine = c.messages.findLast((m) => m.kind === "mine" && m.index < job.card);
  if (c.resume.kind === "resend" && job.service === lim.service && mine) {
    // 바꾼 것이 없고 AI 도 같으면 보통 다시 보내기와 같다('믿고 맡기기'도 그대로)
    await api.send({ id: c.id, text: mine.body, files: mine.files.map((f) => f.path), rewind: mine.index, rewind_body: mine.body, ...ai });
  } else {
    await api.handoff({ id: c.id, index: job.card, ...ai });
  }
  return true;
}
