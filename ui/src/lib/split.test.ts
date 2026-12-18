import { expect, test } from "vitest";
import { parseRoute, parseSplit } from "./split";

test("나눠 맡길 일 제목 아래 번호 목록만 읽는다", () => {
  const body = [
    "좋아요, 이렇게 나눌게요.",
    "",
    "## 나눠 맡길 일",
    "1. 소개 페이지: 가게 소개 글을 따뜻한 말투로 수정해요",
    "2. **메뉴판** — 가격표를 표로 정리해요",
    "3. 사진 - 사진 설명을 붙여요",
    "",
    "## 참고",
    "- 다른 것: 읽으면 안 돼요",
  ].join("\n");
  expect(parseSplit(body)).toEqual([
    { title: "소개 페이지", task: "가게 소개 글을 따뜻한 말투로 수정해요" },
    { title: "메뉴판", task: "가격표를 표로 정리해요" },
    { title: "사진", task: "사진 설명을 붙여요" },
  ]);
});

test("하나뿐이거나 제목이 없으면 계획으로 보지 않는다", () => {
  expect(parseSplit("## 나눠 맡길 일\n1. 하나: 이것만")).toEqual([]);
  expect(parseSplit("1. 가: 나\n2. 다: 라")).toEqual([]);
  expect(parseSplit("```\n## 나눠 맡길 일\n1. 가: 나\n2. 다: 라\n```")).toEqual([]);
});

test("네 개까지만 읽는다", () => {
  const body = "## 나눠 맡길 일\n" + [1, 2, 3, 4, 5].map((n) => `${n}. 일${n}: 할 일 ${n}`).join("\n");
  expect(parseSplit(body).map((p) => p.title)).toEqual(["일1", "일2", "일3", "일4"]);
});

test("폴더별로 맡길 일은 한 폴더여도 읽고, 나눠 맡길 일과 섞지 않는다(이슈 178)", () => {
  const body = "다른 폴더 일이라 계획만 드려요.\n\n## 폴더별로 맡길 일\n1. 메뉴판: 가격을 10% 올려요\n2. 가게 홈: 새 가격을 반영해요";
  expect(parseRoute(body)).toEqual([
    { title: "메뉴판", task: "가격을 10% 올려요" },
    { title: "가게 홈", task: "새 가격을 반영해요" },
  ]);
  expect(parseSplit(body)).toEqual([]);
  expect(parseRoute("## 폴더별로 맡길 일\n1. 메뉴판: 이것만")).toEqual([{ title: "메뉴판", task: "이것만" }]);
  expect(parseRoute("## 나눠 맡길 일\n1. 가: 나\n2. 다: 라")).toEqual([]);
});
