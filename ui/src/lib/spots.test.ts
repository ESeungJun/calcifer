import { expect, test } from "vitest";
import type { DiffLine } from "../app";
import { findSpots, type Spot } from "./spots";

const L = (op: DiffLine["op"], text: string): DiffLine => ({ op, old: null, new: null, text });
/** "-지운 줄" "+추가한 줄" " 같은 줄" */
const hunk = (...lines: string[]) => [lines.map((l) => L(l[0] === "-" ? "del" : l[0] === "+" ? "add" : "same", l.slice(1)))];
/** 읽기 쉽게: '아메리카노 [3,800원>4,000원]' */
const say = (s: Spot) =>
  "text" in s ? `${s.kind}: ${s.text}`
  : "before" in s ? `전: ${s.before} / 지금: ${s.after}`
  : s.pieces.map((p) => (p.op === "del" ? `[${p.text}>` : p.op === "add" ? `${p.text}]` : p.text)).join("");
const all = (path: string, ...lines: string[]) => {
  const r = findSpots(path, hunk(...lines));
  return { said: r.spots.map(say), quiet: r.quiet };
};

test("떨어져 있는 지운 줄과 추가한 줄을 짝지어 바뀐 말만 뽑는다(이슈 443)", () => {
  expect(all("메뉴.md", " # 메뉴", "-- 아메리카노 3,800원", "-- 카페라테 4,300원", "+- 아메리카노 4,000원", "+- 카페라테 4,500원", "+- 말차 라테 5,000원 (계절 한정)", " ", "-영업 시간: 매일 9시부터 21시까지", "+영업 시간: 매일 8시부터 21시까지")).toEqual({
    said: ["아메리카노 [3,800원>4,000원]", "카페라테 [4,300원>4,500원]", "add: 말차 라테 5,000원 (계절 한정)", "영업 시간: 매일 [9시부터>8시부터] 21시까지"],
    quiet: 0,
  });
});

test("가운데 항목을 지우고 다른 항목을 수정해도 짝이 밀리지 않는다", () => {
  expect(all("메뉴.txt", "-에스프레소 3,300원", "-바닐라 라테 4,800원", "-콜드브루 4,500원", "+에스프레소 3,500원", "+콜드브루 4,800원").said).toEqual([
    "에스프레소 [3,300원>3,500원]", "del: 바닐라 라테 4,800원", "콜드브루 [4,500원>4,800원]",
  ]);
});

test("문장을 통째로 새로 쓰면 전과 지금을 따로, 짧으면 한 줄로 잇는다", () => {
  expect(all("소개.md", "-커피와 디저트를 파는 동네 카페입니다.", "+아침 8시부터 직접 구운 빵을 내는 곳이에요.").said).toEqual([
    "전: 커피와 디저트를 파는 동네 카페입니다. / 지금: 아침 8시부터 직접 구운 빵을 내는 곳이에요.",
  ]);
  expect(all("시간.txt", "-9시", "+8시").said).toEqual(["[9시>8시]"]);
});

test("긴 글에서 낱말 하나만 바뀌면 바뀐 자리 둘레만 남기고 낱말 가운데를 자르지 않는다", () => {
  const pre = "저희 가게는 동네에서 십 년째 같은 자리를 지키며 매일 아침 신선한 원두를 볶아 손님께 내고 있는 작은 카페이고 ";
  const post = " 주차는 가게 뒤편에 두 대까지 할 수 있으며 자리가 없으면 건너편 공영 주차장을 이용해 주시면 됩니다";
  const [s] = all("소개.txt", `-${pre}월요일${post}`, `+${pre}화요일${post}`).said;
  expect(s).toMatch(/^… .*\[월요일>화요일\] .*…$/);
  expect(s.length).toBeLessThan(90);
  expect(pre).toContain(s.slice(1, s.indexOf("[")));
});

test("긴 문단의 뒤쪽만 바뀌어도 전과 지금이 똑같이 잘려 보이지 않는다", () => {
  const long = "저희 가게는 매일 아침 신선한 원두를 볶아요. ".repeat(30);
  const [s] = findSpots("소개.txt", hunk(`-${long}${"가나다 ".repeat(40)}끝`, `+${long}${"라마바 사아자 ".repeat(40)}끝`)).spots;
  expect("before" in s && s.before !== s.after && s.before.startsWith("…") && s.before.includes("가나다") && s.after.includes("라마바")).toBe(true);
  // 여러 곳이 바뀐 긴 문단은 바뀐 자리만 이어 보인다
  const mid = (a: string, b: string, c: string) => `${long}영업은 ${a}부터 ${long}마감은 ${b}까지 ${long}쉬는 날은 ${c}`;
  expect(all("소개.txt", `-${mid("9시", "21시", "월요일")}`, `+${mid("8시", "22시", "화요일")}`).said[0]).toMatch(/^….*\[9시부터>8시부터\] .*….*\[21시까지>22시까지\] .*….*\[월요일>화요일\]$/);
});

test("글을 덧붙이거나 덜기만 했으면 그 글만 표시한다", () => {
  expect(all("안내.txt", "-주차 안내", "+주차 안내 가게 뒤편에 두 대까지 할 수 있어요 자리가 없으면 말씀해 주세요").said).toEqual(["주차 안내 가게 뒤편에 두 대까지 할 수 있어요 자리가 없으면 말씀해 주세요]"]);
});

test("웹페이지 안의 스크립트 줄은 코드로 보고, 태그로 시작하는 글은 그대로 읽는다", () => {
  expect(all("index.html", "+  document.querySelector('#a').innerHTML = '<b>' + n + '</b>';", "+  if (a < b) return;")).toEqual({ said: [], quiet: 2 });
  expect(all("index.html", "+  box.innerHTML = '<b>오늘은 쉬어요</b>';").said).toEqual(["add: 오늘은 쉬어요"]);
  expect(all("index.html", "+  <p>커피 &amp; 빵&nbsp;</p>", "+  커피 &amp;").said).toEqual(["add: 커피 & 빵", "add: 커피 &"]);
});

test("웹페이지는 태그를 뺀 글로 보이고, 태그·꾸밈만 바뀐 곳은 센다", () => {
  expect(all("index.html", '-  <p class="price">아메리카노 3,800원</p>', '+  <p class="price big">아메리카노 4,000원 &amp; 쿠키</p>')).toEqual({ said: ["아메리카노 [3,800원>4,000원 & 쿠키]"], quiet: 0 });
  expect(all("index.html", '-<p class="a">그대로</p>', '+<p class="b">그대로</p>')).toEqual({ said: [], quiet: 1 });
  expect(all("index.html", "-  color: red;", "+  color: blue;", " ", "+<div>", '+  class="hero"')).toEqual({ said: [], quiet: 3 });
  expect(all("index.html", '-  const t = "어서 오세요";', '+  const t = "반갑습니다";').said).toEqual(["[어서 오세요>반갑습니다]"]);
});

test("꾸밈·코드 파일은 사람이 읽는 글만 보이고 나머지는 센다", () => {
  expect(all("style.css", "-.a { color: red; }", "+.a { color: blue; }", "+.b { top: 0; }")).toEqual({ said: [], quiet: 2 });
  expect(all("menu.js", '-  { name: "아메리카노", price: 3800 },', '+  { name: "아메리카노", price: 4000 },').said).toEqual(["아메리카노 [3800>4000]"]);
  expect(all("app.ts", "-const n = 1;", "+const n = 2;")).toEqual({ said: [], quiet: 1 });
  expect(all("app.py", "-# 예전 설명", "+# 새 설명")).toEqual({ said: [], quiet: 1 });
});

test("표와 자료 파일은 따옴표·쉼표를 걷어 낸다", () => {
  expect(all("가격.csv", '-라떼,"4,300",우유', '+라떼,"4,500",우유').said).toEqual(["라떼 [4,300>4,500] 우유"]);
  expect(all("menu.json", '-  "price": 3800,', '+  "price": 4000,', "+  },").said).toEqual(["price: [3800>4000]"]);
  expect(all("메뉴.md", "-| 라떼 | 4,300원 |", "+| 라떼 | 4,500원 |", "+|---|---|").said).toEqual(["라떼 [4,300원>4,500원]"]);
});

test("글머리표·링크 주소만 바뀌면 글은 그대로로 본다. 빈 줄은 세지 않는다", () => {
  expect(all("메뉴.md", "-- 라떼", "+* 라떼", " ", "+")).toEqual({ said: [], quiet: 1 });
  expect(all("메뉴.md", "-[지도](https://a.example)", "+[지도](https://b.example)")).toEqual({ said: [], quiet: 1 });
});

test("새 파일·지운 파일은 줄마다 추가·삭제, 아주 많은 줄과 긴 줄도 바로 끝난다", () => {
  expect(all("새.txt", "+첫 줄", "+둘째 줄").said).toEqual(["add: 첫 줄", "add: 둘째 줄"]);
  expect(all("옛.txt", "-안내").said).toEqual(["del: 안내"]);
  const many = [...Array.from({ length: 1000 }, (_, i) => `-항목 ${i} 가격 1,000원`), ...Array.from({ length: 1000 }, (_, i) => `+항목 ${i} 가격 2,000원`)];
  const t0 = performance.now();
  expect(all("큰.txt", ...many).said.length).toBe(1000);
  const long = "가나 다라 ".repeat(800);
  expect(all("긴.txt", `-${long}`, `+${long}끝`).said.length).toBe(1);
  expect(performance.now() - t0).toBeLessThan(2000);
});
