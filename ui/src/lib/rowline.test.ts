import { describe, expect, it } from "vitest";
import type { Row } from "../app";
import { modelName, rowLine, rowModel } from "./rowline";

const base: Row = {
  id: "a", folder: "/f", folder_name: "f", title: "가격표", status: "idle",
  meta: "Claude Code, 기본 모델, 자동", updated: 1000, live: null,
};

describe("rowLine", () => {
  it("도는 대화는 시간 자리에 몇 단계째인지, 상태 글에 단계 이름(이슈 372)", () => {
    const r: Row = { ...base, status: "running", meta: "Claude Code, Opus 5.5, 균형", live: { stage: "구현", step: 2, steps: 4, started: 1000 } };
    expect(rowLine(r, 1075)).toEqual({ state: "만들기 중 (2/4단계)", model: "Opus 5.5", time: "2/4" });
    // 단계가 하나뿐이면 지난 시간
    expect(rowLine({ ...r, live: { stage: "구현", step: 1, steps: 1, started: 1000 } }, 1075)?.time).toBe("1분 15초");
  });
  it("확인을 기다리면 그렇게 말하고, 끝난 대화는 끝난 상태와 지난 시각", () => {
    expect(rowLine({ ...base, status: "waiting", live: { stage: "요청 확인", step: 0, steps: 0, started: 990 } }, 1000)?.state).toBe("확인을 기다려요");
    expect(rowLine(base, 1000 + 3 * 3600)).toEqual({ state: "완료", model: "", time: "3시간 전" });
    expect(rowLine({ ...base, status: "failed" }, 1100)?.state).toBe("실패했어요");
    // 진행 정보 없이 확인 대기만 와도 끝났다고 보이지 않아요(2026-12-14 화면 캡처에서 찾음)
    expect(rowLine({ ...base, status: "waiting", live: null }, 1000)?.state).toBe("확인을 기다려요");
  });
  it("아직 보낸 것이 없으면 둘째 줄이 없어요", () => {
    expect(rowLine({ ...base, meta: "" }, 1000)).toBeNull();
  });
  it("모델 이름은 기본 모델이면 서비스 이름", () => {
    expect(modelName("Codex, 기본 모델, 자동")).toBe("Codex");
    expect(modelName("")).toBe("");
  });
  it("줄에 보일 모델은 고른 모델만, 기본 모델이면 비워요(서비스 아이콘이 대신해요)", () => {
    expect(rowModel("Claude Code, Opus 5.5, 균형")).toBe("Opus 5.5");
    expect(rowModel("Codex, 기본 모델, 자동")).toBe("");
    expect(rowModel("")).toBe("");
  });
});
