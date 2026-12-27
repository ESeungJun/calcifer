// 기록 → 화면 묶음. 내 요청 하나와 그 뒤 AI 쪽 기록을 한 차례(turn)로 묶고,
// 시스템 기록(작업 내역·단계 보고서)은 접히는 '작업 내역'으로, 사람이 볼 것은 밖으로 나눈다(#99).
import type { Conversation, Handed, StageLog, View } from "../app";
import type { Review } from "./check";
import { t, tk } from "../i18n/index.svelte";

/** stopped: 실패가 아니라 사용자가 직접 멈춘 단계(이슈 469) */
export type Stage = { log: StageLog | null; report: View | null; stopped?: boolean };
export type AiTurn = {
  stages: Stage[];
  /** 밖에 보일 것: 답·계획·변경 요약·안내·오류·결과 보고 */
  shown: Review[];
  /** 한도로 멈춘 일을 이어받은 차례(이슈 481). to 는 이 차례의 AI */
  handed: (Handed & { to: string }) | null;
};
export type Turn = { mine: View | null; ai: AiTurn };

const STAGE_NAMES = ["설계", "구현", "유지보수", "보안 검토"]; // i18n-ok: 엔진이 보내는 단계 이름과 비교
// 엔진 단계 이름(run.rs "요청 확인", engine.rs Role::name)을 화면에 보일 때 쓰는 말. 엔진 값은 그대로 두고 그릴 때만 바꾼다.
// 비개발자에게 '구현·유지보수·보안 검토' 대신 하는 일을 쉬운 말로 보인다(이슈 400, 2026-12-21 컨셉 점검)
const STAGE_LABELS: Readonly<Record<string, string>> = {
  "요청 확인": tk("요청 확인"), // i18n-ok: 엔진 값 → 화면 말
  답변: tk("답변"),
  설계: tk("계획"), // i18n-ok: 엔진 값
  구현: tk("만들기"), // i18n-ok: 엔진 값
  유지보수: tk("다듬기"), // i18n-ok: 엔진 값
  "보안 검토": tk("안전 점검"), // i18n-ok: 엔진 값
  넘기기: tk("넘기기"),
};
export function stageName(stage: string): string {
  const shown = STAGE_LABELS[stage];
  return shown ? t(shown) : stage;
}

/** 이 차례에 일한 AI 이름 */
const makerOf = (turn: Turn) => (turn.mine?.meta ?? "").split(",")[0].trim();

export function group(views: View[]): Turn[] {
  const turns: Turn[] = [];
  let cur: Turn | null = null;
  const fresh = (mine: View | null): Turn => ({ mine, ai: { stages: [], shown: [], handed: null } });
  for (const v of views) {
    const stop = v.fault?.cause === "stop";
    if (v.kind === "mine") {
      cur = fresh(v);
      turns.push(cur);
      continue;
    }
    if (!cur) {
      cur = fresh(null);
      turns.push(cur);
    }
    const ai: AiTurn = cur.ai;
    if (v.kind === "handoff") {
      if (v.handoff) ai.handed = { ...v.handoff, to: makerOf(cur) };
    } else if (v.kind === "opinion") {
      const review = ai.shown.findLast((x) => x.kind === "review");
      if (review) review.opinion = v.opinion;
    } else if (v.kind === "log") {
      ai.stages.push({ log: v.log, report: null });
    } else if (v.kind === "report") {
      // 단계 보고서는 바로 앞 작업 내역(같은 단계)에 붙인다
      const last = ai.stages[ai.stages.length - 1];
      if (last && !last.report && last.log?.stage === v.title) last.report = v;
      else ai.stages.push({ log: null, report: v });
      // 실패한 단계와 구현 결과는 사람이 볼 수 있게 밖에도 둔다
      const ran = last?.log?.stage === v.title;
      const failed = ran && last?.log?.failed;
      if (failed && stop) last.stopped = true;
      // 멈추면 뒤 단계도 모두 '멈춤'으로 온다. 카드는 하나면 된다
      if (stop && ai.shown.some((x) => x.fault?.cause === "stop")) continue;
      if (failed) ai.shown.push({ ...v, kind: "error" });
      // i18n-ok: 엔진 단계 이름과 비교하고, AiTurn 이 알아보는 표시 값(그릴 때 t 로 바꿈)
      else if (v.title === "구현") ai.shown.push({ ...v, kind: "answer", title: "결과 보고" });
      // 보안 검토는 결과 카드로 밖에 둔다(이슈 149). 돌지 않은 검토(중지)는 '고칠 것 없음'으로 보이지 않게 오류로.
      // 작업 내역이 아예 없는 1.x 기록은 예전처럼 접어 둔다
      else if (v.title === "보안 검토") { // i18n-ok: 엔진 단계 이름과 비교
        if (ran) ai.shown.push({ ...v, kind: "review", by: last?.log?.by, maker: makerOf(cur), version: cur.mine?.versions });
        else if (ai.stages.some((s) => s.log)) ai.shown.push({ ...v, kind: "error" });
      }
    } else {
      const last = ai.stages[ai.stages.length - 1];
      if (stop && last?.log?.failed) last.stopped = true;
      ai.shown.push(v);
    }
  }
  // 엔진은 점검 결과와 한도 카드를 변경 요약보다 먼저 남긴다. 다음에 할 일이 담긴 카드라 그 차례의 맨 아래에 둔다(이슈 481·482)
  const late = (v: View) => (v.kind === "limit" ? 2 : v.kind === "review" && v.fixes?.length ? 1 : 0);
  for (const { ai } of turns) ai.shown.sort((a, b) => late(a) - late(b));
  return turns;
}

export function seconds(n: number): string {
  if (n < 60) return t("{n}초", { n });
  const m = Math.floor(n / 60);
  const s = n % 60;
  return s ? t("{m}분 {s}초", { m, s }) : t("{m}분", { m });
}

export function tokens(n: number): string {
  if (n >= 1_000_000) return t("{v}백만", { v: (n / 1_000_000).toFixed(1) });
  if (n >= 1000) return t("{v}천", { v: (n / 1000).toFixed(1) });
  return `${n}`;
}

/** 접힌 작업 내역 한 줄 요약 */
export function summary(stages: Stage[]): string {
  const logs = stages.map((s) => s.log).filter((l): l is StageLog => !!l);
  if (!logs.length) return "";
  const names = logs.map((l) => l.stage);
  const total = logs.reduce((a, l) => a + l.seconds, 0);
  const items = logs.flatMap((l) => l.items);
  const count = (k: string) => items.filter((i) => i.kind === k).length;
  const parts: string[] = [];
  // i18n-ok: 엔진이 보내는 작업 종류 이름과 비교
  const read = count("읽기");
  // 옛 기록은 "고치기"로 저장돼 있다(#357 에서 "수정"으로 바꿈): 둘 다 센다
  const wrote = count("쓰기") + count("수정") + count("고치기"); // i18n-ok: 위와 같음
  const skills = count("스킬"); // i18n-ok: 위와 같음
  const agents = count("에이전트"); // i18n-ok: 위와 같음
  if (read) parts.push(t("읽은 파일 {n}개", { n: read }));
  if (wrote) parts.push(t("쓴 파일 {n}개", { n: wrote }));
  if (skills) parts.push(t("스킬 {n}개", { n: skills }));
  if (agents) parts.push(t("도우미 {n}번", { n: agents }));
  // i18n-ok: 엔진 단계 이름과 비교
  const steps = names.some((n) => STAGE_NAMES.includes(n)) ? names.filter((n) => n !== "요청 확인").map(stageName).join(" → ") : "";
  const bad = stages.filter((s) => s.log?.failed);
  const failed = bad.some((s) => !s.stopped);
  const head = steps
    ? failed ? t("{steps} 중 실패", { steps }) : bad.length ? t("{steps} 중 멈춤", { steps }) : t("{steps} 끝", { steps })
    : failed ? t("요청 확인 실패") : bad.length ? t("요청 확인 중 멈춤") : t("요청 확인 끝");
  const what = parts.length ? `, ${parts.join(", ")}` : "";
  return `${head}${what} (${seconds(total)})`;
}

/** 이 대화에서 쓴 양(이슈 158): 단계 기록의 토큰·추정 비용을 더한다. 쓴 것이 없으면 null */
export function chatUsage(messages: View[]): { tokens: number; cost: number } | null {
  let tokens = 0;
  let cost = 0;
  for (const m of messages) {
    if (!m.log) continue;
    tokens += m.log.tokens || 0;
    cost += m.log.cost || 0;
  }
  return tokens > 0 ? { tokens, cost } : null;
}

/** 대화 상태 칸(이슈 300)에 보일 값: 맥락(엔진이 잰 글자 수·한도·길이 단계)과 쓴 양(토큰·추정 비용·요청·단계) */
export type ChatStat = { used: number; limit: number; level: number; tokens: number; cost: number; asks: number; stages: number };

export function chatStat(conv: Conversation): ChatStat {
  const u = chatUsage(conv.messages);
  const [used, limit] = conv.context ?? [0, 0];
  return {
    used,
    limit,
    level: conv.length ?? 0,
    tokens: u?.tokens ?? 0,
    cost: u?.cost ?? 0,
    asks: conv.messages.filter((m) => m.kind === "mine").length,
    stages: conv.messages.filter((m) => !!m.log).length,
  };
}
