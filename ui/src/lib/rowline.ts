// 왼쪽 목록 대화 줄의 둘째 줄(#118): 지금 무엇을 하는지, 어떤 모델로, 얼마나 됐는지.
// 개발 용어 없이 읽히게 쓴다. 화면 없이 시험할 수 있게 계산만 여기에 둔다.
import type { Row } from "../app";
import { t } from "../i18n/index.svelte";
import { ago, clockAt } from "./time";
import { seconds, stageName } from "./turns";

export type RowLine = { state: string; model: string; time: string };

/** "Claude Code, Opus 5.5, 균형" → 보일 모델 이름. 기본 모델이면 서비스 이름 */
export function modelName(meta: string | undefined): string {
  const [svc = "", model = ""] = (meta ?? "").split(",").map((s) => s.trim());
  return !model || model === "기본 모델" ? svc : model; // i18n-ok: 엔진이 저장한 모델 이름과 비교
}

/** 둘째 줄. 아직 아무것도 보내지 않은 대화는 null */
export function rowLine(r: Row, now: number, resume?: number): RowLine | null {
  const model = modelName(r.meta);
  // 한도가 풀리면 다시 보내기로 예약한 대화(#120 P1-5): 일하는 중이 아니면 예약을 먼저 알린다
  if (resume && !r.live) return { state: t("다시 보내기 예약"), model, time: clockAt(resume, now) };
  // 확인 대기는 진행 정보가 없어도 먼저 알린다(끝났다고 보이면 안 됨)
  if (r.status === "waiting") {
    return { state: t("확인을 기다려요"), model, time: r.live ? seconds(Math.max(0, now - r.live.started)) : "" };
  }
  if (r.live && r.status === "running") {
    const { step, steps } = r.live;
    const stage = stageName(r.live.stage);
    const state = steps > 1 ? t("{stage} 중 ({step}/{steps}단계)", { stage, step, steps }) : t("{stage} 중", { stage });
    return { state, model, time: seconds(Math.max(0, now - r.live.started)) };
  }
  if (!r.meta) return null;
  const state =
    r.pick && (r.status === "idle" || r.status === "unread") ? t("골라 주세요")
    :     r.status === "queued" ? t("차례를 기다려요")
    : r.status === "failed" ? t("실패했어요")
    : r.status === "unread" ? t("새 답이 있어요")
    : t("끝났어요");
  return { state, model, time: r.updated ? ago(r.updated, now) : "" };
}
