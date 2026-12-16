// 기록 → 화면 묶음. 내 요청 하나와 그 뒤 AI 쪽 기록을 한 차례(turn)로 묶고,
// 시스템 기록(작업 내역·단계 보고서)은 접히는 '작업 내역'으로, 사람이 볼 것은 밖으로 나눈다(#99).
import type { StageLog, View } from "../app";

export type Stage = { log: StageLog | null; report: View | null };
export type AiTurn = {
  stages: Stage[];
  /** 밖에 보일 것: 답·계획·변경 요약·안내·오류·결과 보고 */
  shown: View[];
};
export type Turn = { mine: View | null; ai: AiTurn };

const STAGE_NAMES = ["설계", "구현", "유지보수", "보안 검토"];

export function group(views: View[]): Turn[] {
  const turns: Turn[] = [];
  let cur: Turn | null = null;
  const fresh = (mine: View | null): Turn => ({ mine, ai: { stages: [], shown: [] } });
  for (const v of views) {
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
    if (v.kind === "log") {
      ai.stages.push({ log: v.log, report: null });
    } else if (v.kind === "report") {
      // 단계 보고서는 바로 앞 작업 내역(같은 단계)에 붙인다
      const last = ai.stages[ai.stages.length - 1];
      if (last && !last.report && last.log?.stage === v.title) last.report = v;
      else ai.stages.push({ log: null, report: v });
      // 실패한 단계와 구현 결과는 사람이 볼 수 있게 밖에도 둔다
      const ran = last?.log?.stage === v.title;
      const failed = ran && last?.log?.failed;
      if (failed) ai.shown.push({ ...v, kind: "error" });
      else if (v.title === "구현") ai.shown.push({ ...v, kind: "answer", title: "결과 보고" });
      // 보안 검토는 결과 카드로 밖에 둔다(이슈 149). 돌지 않은 검토(중지)는 '고칠 것 없음'으로 보이지 않게 오류로.
      // 작업 내역이 아예 없는 1.x 기록은 예전처럼 접어 둔다
      else if (v.title === "보안 검토") {
        if (ran) ai.shown.push({ ...v, kind: "review" });
        else if (ai.stages.some((s) => s.log)) ai.shown.push({ ...v, kind: "error" });
      }
    } else {
      ai.shown.push(v);
    }
  }
  return turns;
}

export function seconds(n: number): string {
  if (n < 60) return `${n}초`;
  const m = Math.floor(n / 60);
  const s = n % 60;
  return s ? `${m}분 ${s}초` : `${m}분`;
}

export function tokens(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}백만`;
  if (n >= 1000) return `${(n / 1000).toFixed(1)}천`;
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
  const read = count("읽기");
  const wrote = count("쓰기") + count("고치기");
  const skills = count("스킬");
  const agents = count("에이전트");
  if (read) parts.push(`읽은 파일 ${read}개`);
  if (wrote) parts.push(`쓴 파일 ${wrote}개`);
  if (skills) parts.push(`스킬 ${skills}개`);
  if (agents) parts.push(`에이전트 ${agents}번`);
  const steps = names.some((n) => STAGE_NAMES.includes(n)) ? names.filter((n) => n !== "요청 확인").join(" → ") : "";
  const failed = logs.some((l) => l.failed);
  const head = steps ? `${steps} ${failed ? "중 실패" : "끝"}` : failed ? "요청 확인 실패" : "요청 확인 끝";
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

/** 이 대화 사용량 한 줄 */
export function usageLine(u: { tokens: number; cost: number }): string {
  const won = u.cost >= 0.01 ? ` (추정 비용 ${"$"}${u.cost.toFixed(2)})` : "";
  return `이 대화에서 쓴 양: 토큰 ${tokens(u.tokens)}${won}`;
}
