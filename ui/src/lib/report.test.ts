import { expect, it } from "vitest";
import { bugReport, maskHome } from "./report";

it("알림 글에 버전·운영체제·최근 오류를 붙이고 경로의 사용자 이름은 가린다(이슈 160)", () => {
  expect(maskHome("'/Users/홍길동/Desktop/가게' 를 못 열었어요")).toBe("'~/Desktop/가게' 를 못 열었어요");
  expect(maskHome("C:\\Users\\kim\\문서\\a.txt")).toBe("~\\문서\\a.txt");
  expect(maskHome("/home/lee/work")).toBe("~/work");
  const errors = Array.from({ length: 12 }, (_, i) => ({ at: new Date(2026, 11, 16, 9, i).getTime(), text: `오류 ${i} /Users/me/a` }));
  const text = bugReport({ what: "  보내기가 멈춰요 ", version: "2.1.0", os: "macos", arch: "aarch64", errors });
  expect(text).toContain("보내기가 멈춰요");
  expect(text).toContain("- Calcifer 2.1.0\n- macos (aarch64)");
  expect(text).not.toContain("오류 1 ");
  expect(text).toContain("- 12/16 09:11 오류 11 ~/a");
  expect(text).not.toContain("/Users/me");
  expect(bugReport({ what: "", version: "1", os: "windows", arch: "x86_64", errors: [] })).toContain("## 최근 오류 알림\n- 없음");
});

it("예기치 않게 꺼진 기록이 있으면 글 끝에 붙인다(이슈 459)", () => {
  const r = { what: "꺼졌어요", version: "2.1.0", os: "macos", arch: "aarch64", errors: [] };
  const at = new Date(2026, 11, 22, 9, 5).getTime();
  const text = bugReport({ ...r, crashes: [{ at, version: "2.0.0", place: "src/run.rs:120", what: "" }] });
  expect(text).toContain("## 예기치 않게 꺼진 기록\n- 12/22 09:05 Calcifer 2.0.0 src/run.rs:120\n");
  expect(bugReport({ ...r, crashes: [] })).toBe(bugReport(r));
  expect(bugReport(r)).not.toContain("꺼진 기록");
});
