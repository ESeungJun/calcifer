// Node 25 부터 Node 가 전역에 자기 localStorage 를 둔다. --localstorage-file 없이 돌면 값이 undefined 인데
// jsdom 의 localStorage 를 가려서 저장소를 쓰는 화면 시험이 실패했다(이슈 312). jsdom 것으로 다시 잇는다.
// jsdom 없이 도는 시험 파일(tokens.test.ts)에는 손대지 않는다
const dom = (globalThis as any).jsdom;
if (globalThis.localStorage === undefined && dom) {
  Object.defineProperty(globalThis, "localStorage", { value: dom.window.localStorage, configurable: true, writable: true });
}
// 시험은 한국어 화면으로 돈다(이슈 246). jsdom 의 기본 언어(en-US)를 따라 영어가 되지 않게
Object.defineProperty(navigator, "language", { value: "ko-KR", configurable: true });
try { localStorage.removeItem("calcifer.lang"); } catch { /* 없으면 그만 */ }
