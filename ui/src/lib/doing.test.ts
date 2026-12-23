import { expect, test } from "vitest";
import { aside, doing, recent } from "./doing";

const a = (kind: string, detail = "") => ({ kind, detail });

test("작업 종류를 쉬운 말로 바꾼다: 도구 이름과 경로를 그대로 보이지 않는다(이슈 483)", () => {
  expect(doing(a("수정", "src/pages/index.html"))).toBe("index.html 수정 중");
  expect(doing(a("읽기", ""))).toBe("파일 읽는 중");
  expect(doing(a("연결", "browser browser_snapshot"))).toBe("브라우저 화면 보는 중");
  expect(doing(a("연결", "desktop desktop_press"))).toBe("앱 조작 중");
  expect(doing(a("연결", "notion search"))).toBe("notion 쓰는 중");
  expect(doing(a("웹 검색", "'카페 메뉴'"))).toBe("웹에서 '카페 메뉴' 찾는 중");
  expect(doing(a("도구", "TodoWrite"))).toBe("작업 중");
});

test("최근 한 일: 지금 하는 일은 빼고, 이어진 같은 일은 묶고, 같은 파일은 한 번으로 센다", () => {
  expect(recent([a("읽기", "a.md"), a("읽기", "b.md"), a("생각", "음"), a("수정", "a.md"), a("수정", "a.md"), a("명령", "npm test"), a("읽기", "c.md")]))
    .toEqual(["파일 2개 읽음", "a.md 수정함", "명령 실행함"]);
  expect(recent([a("읽기", "a.md")])).toEqual([]);
  expect(recent([a("쓰기", "1"), a("읽기", "2"), a("쓰기", "3"), a("읽기", "4"), a("쓰기", "5")])).toEqual(["2 읽음", "3 작성함", "4 읽음"]);
});

test("덧붙임: 생각은 꾸밈 기호를 벗긴 첫 줄, 명령은 코드로", () => {
  expect(aside(a("생각", "\n**메뉴 정리**\n본문"))).toEqual({ text: "메뉴 정리", code: false });
  expect(aside(a("명령", "npm test"))).toEqual({ text: "npm test", code: true });
  expect(aside(a("읽기", "a"))).toBeNull();
});
