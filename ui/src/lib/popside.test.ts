import { afterEach, expect, test } from "vitest";
import { outside, popSide } from "./popside";

const at = (top: number, bottom: number) => ({ getBoundingClientRect: () => ({ top, bottom }) }) as unknown as Element;
const was = window.innerHeight;
afterEach(() => Object.defineProperty(window, "innerHeight", { value: was, configurable: true }));

test("자리가 넓은 쪽으로 펼치고, 그 자리보다 길어지지 않는다(이슈 483)", () => {
  Object.defineProperty(window, "innerHeight", { value: 800, configurable: true });
  expect(popSide(at(740, 770))).toEqual({ down: false, max: 520 }); // 화면 아래 입력창: 예전처럼 위로
  expect(popSide(at(350, 380))).toEqual({ down: true, max: 408 }); // 가운데 입력창: 아래가 넓다
  expect(popSide(at(500, 530))).toEqual({ down: false, max: 448 });
  expect(popSide(null)).toEqual({ down: false, max: 520 });
});

test("누른 단추가 그 자리에서 사라져도 안쪽을 누른 것으로 본다(이슈 483: '새 폴더 만들기'를 누르면 메뉴가 닫히던 것)", () => {
  document.body.innerHTML = '<div class="menu"><button id="in">새 폴더</button></div><button id="out">밖</button>';
  const seen: boolean[] = [];
  const listen = (e: Event) => seen.push(outside(e, ".menu"));
  window.addEventListener("click", listen);
  const inside = document.getElementById("in")!;
  inside.addEventListener("click", () => inside.remove());
  inside.click();
  document.getElementById("out")!.click();
  window.removeEventListener("click", listen);
  expect(seen).toEqual([false, true]);
});
