// 시험은 한국어 화면으로 돈다(이슈 246). jsdom 의 기본 언어(en-US)를 따라 영어가 되지 않게
Object.defineProperty(navigator, "language", { value: "ko-KR", configurable: true });
try { localStorage.removeItem("calcifer.lang"); } catch { /* 없으면 그만 */ }
