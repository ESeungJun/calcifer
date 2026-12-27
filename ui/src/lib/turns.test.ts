import { expect, test } from "vitest";
import type { View } from "../app";
import { chatStat, chatUsage, group, stageName, summary } from "./turns";
import type { Conversation } from "../app";
import { setLang } from "../i18n/index.svelte";

const v = (kind: View["kind"], title = "", extra: Partial<View> = {}): View => ({
  kind, title, body: title, html: null, meta: "", files: [], log: null, head: "", changes: [], more: "", index: 0, versions: 1, at: 0, ...extra,
});
const log = (stage: string, failed = false) =>
  v("log", "작업 내역", { log: { stage, seconds: 10, tokens: 5, cost: 0, items: [{ kind: "읽기", detail: "a.txt" }], denied: [], failed } });

test("시스템 기록은 작업 내역으로 접고 사람이 볼 것만 밖에 둔다(#99)", () => {
  const turns = group([
    v("mine", "요청"),
    log("요청 확인"),
    v("plan", "변경 계획"),
    log("구현"),
    v("report", "구현"),
    log("보안 검토"),
    v("report", "보안 검토"),
    v("summary", "변경 요약"),
  ]);
  expect(turns).toHaveLength(1);
  const ai = turns[0].ai;
  expect(ai.stages.map((s) => s.log?.stage)).toEqual(["요청 확인", "구현", "보안 검토"]);
  expect(ai.stages[1].report?.title).toBe("구현");
  // 밖: 계획, 구현 결과 보고, 검토 결과 카드(이슈 149), 변경 요약
  expect(ai.shown.map((s) => s.title)).toEqual(["변경 계획", "결과 보고", "보안 검토", "변경 요약"]);
  expect(ai.shown[2].kind).toBe("review");
});

test("실패한 단계 보고서는 오류 카드로 밖에 보인다", () => {
  const turns = group([v("mine", "요청"), log("설계", true), v("report", "설계")]);
  expect(turns[0].ai.shown[0].kind).toBe("error");
});

test("접힌 줄 요약", () => {
  const s = summary([{ log: log("구현").log, report: null }, { log: log("보안 검토").log, report: null }]);
  expect(s).toBe("만들기 → 안전 점검 끝, 읽은 파일 2개 (20초)");
});

test("접힌 줄 요약은 옛 기록의 '고치기'도 쓴 파일로 센다(이슈 357)", () => {
  const l = log("구현").log!;
  l.items = [{ kind: "고치기", detail: "a.txt" }, { kind: "수정", detail: "b.txt" }, { kind: "쓰기", detail: "c.txt" }];
  expect(summary([{ log: l, report: null }])).toContain("쓴 파일 3개");
});

import { serviceOf } from "./ServiceIcon.svelte";

test("AI 아바타는 그 차례에 쓴 서비스 아이콘을 고른다", () => {
  expect(serviceOf("Codex, gpt-5.5, 자동", "Claude Code")).toBe("codex");
  expect(serviceOf("Claude Code, Opus 5.5, 깊게", "Codex")).toBe("claude");
  // 내 요청 줄이 없으면(답만 있는 옛 기록) 고른 서비스를 따른다
  expect(serviceOf(undefined, "Codex")).toBe("codex");
  expect(serviceOf("", "Claude Code")).toBe("claude");
});

test("중지로 돌지 않은 보안 검토는 검토 결과 카드가 아니라 오류로 보인다(이슈 149)", () => {
  const turns = group([v("mine", "요청"), log("구현", true), v("report", "구현"), v("report", "보안 검토")]);
  expect(turns[0].ai.shown.map((s) => s.kind)).toEqual(["error", "error"]);
});

test("작업 내역이 없는 1.x 기록의 보안 검토는 예전처럼 접어 둔다", () => {
  const turns = group([v("mine", "요청"), v("report", "구현"), v("report", "보안 검토")]);
  expect(turns[0].ai.shown.map((s) => s.title)).toEqual(["결과 보고"]);
});

test("이 대화에서 쓴 양은 단계 기록을 합치고, 대화 상태 칸 값으로 모인다(이슈 158·300)", () => {
  expect(chatUsage([v("mine", "요청"), v("answer", "답")])).toBeNull();
  const a = v("log", "작업 내역", { log: { stage: "답", seconds: 1, tokens: 1200, cost: 0.004, items: [], denied: [], failed: false } });
  const b = v("log", "작업 내역", { log: { stage: "구현", seconds: 1, tokens: 3400, cost: 0.31, items: [], denied: [], failed: true } });
  const u = chatUsage([v("mine", "요청"), a, b])!;
  expect(u.tokens).toBe(4600);
  expect(u.cost).toBeCloseTo(0.314);
  const conv = { messages: [v("mine", "요청"), a, b, v("mine", "또")], context: [6000, 10000], length: 1 } as unknown as Conversation;
  expect(chatStat(conv)).toEqual({ used: 6000, limit: 10000, level: 1, tokens: 4600, cost: expect.closeTo(0.314), asks: 2, stages: 2 });
});

test("엔진 단계 이름은 화면 언어로 보이고 모르는 이름은 그대로 둔다(이슈 246)", () => {
  setLang("en");
  // 이슈 400: 화면에는 쉬운 말(안전 점검·만들기)로 보인다
  expect(stageName("보안 검토")).toBe("Safety check");
  expect(stageName("구현")).toBe("Create");
  expect(stageName("새 단계")).toBe("새 단계");
  setLang("ko");
  expect(stageName("보안 검토")).toBe("안전 점검");
});

test("직접 멈춘 단계는 실패가 아니라 멈춤으로 적고, 멈춤 카드는 하나만 둔다(이슈 469)", () => {
  const stop = { fault: { cause: "stop" as const, title: "여기서 멈췄어요", todo: "", raw: "" } };
  const [cut] = group([v("mine", "요청"), log("구현", true), { ...v("report", "구현"), ...stop }, { ...v("report", "보안 검토"), ...stop }]);
  expect(cut.ai.shown.map((x) => x.title)).toEqual(["구현"]);
  expect(cut.ai.stages.map((x) => !!x.stopped)).toEqual([true, false]);
  expect(summary(cut.ai.stages)).toContain("만들기 중 멈춤");
  const [asked] = group([v("mine", "요청"), log("요청 확인", true), { ...v("error", "요청 확인 실패"), ...stop }]);
  expect(summary(asked.ai.stages)).toContain("요청 확인 중 멈춤");
  // '바로 보내기'로 멈춘 요청 확인은 안내 한 줄로 온다
  const [jumped] = group([v("mine", "요청"), log("요청 확인", true), { ...v("note", "안내"), ...stop }]);
  expect(summary(jumped.ai.stages)).toContain("요청 확인 중 멈춤");
  // 실패한 뒤에 멈췄으면 실패는 실패로 남는다
  const [both] = group([v("mine", "요청"), log("구현", true), v("report", "구현"), { ...v("report", "보안 검토"), ...stop }]);
  expect(summary(both.ai.stages)).toContain("만들기 중 실패");
  expect(both.ai.shown.map((x) => x.title)).toEqual(["구현", "보안 검토"]);
});

test("점검한 AI 와 만든 AI 의 의견을 점검 카드에 붙이고, 고칠 것이 있으면 변경 요약 아래에 둔다(이슈 482)", () => {
  const v = (kind: string, title: string, more: object = {}) => ({ kind, title, body: "", html: null, meta: "", files: [], log: null, head: "", changes: [], more: "", ...more }) as unknown as View;
  const by = { service: "Codex" };
  const opinion = { service: "Claude Code", views: [{ fix: 0, agree: true, why: "" }] };
  const turn = (fixes: string[]) => group([
    v("mine", "나", { meta: "Claude Code, 기본 모델, 자동" }),
    v("log", "작업 내역", { log: { stage: "보안 검토", seconds: 1, tokens: 0, cost: 0, items: [], denied: [], failed: false, by } }),
    v("report", "보안 검토", { fixes }),
    v("opinion", "점검 의견", { opinion }),
    v("summary", "변경 요약"),
  ])[0].ai.shown;
  const shown = turn(["가격"]);
  expect(shown.map((x) => x.kind)).toEqual(["summary", "review"]);
  expect(shown[1]).toMatchObject({ by, opinion, maker: "Claude Code" });
  expect(turn([]).map((x) => x.kind)).toEqual(["review", "summary"]);
});
