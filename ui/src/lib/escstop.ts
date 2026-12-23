// Esc 로 멈추기(이슈 326): 이 키 입력이 지금 일을 멈추라는 뜻인지 가린다.
// 다른 것이 Esc 를 먼저 쓴 경우(확인 상자·@ 목록은 전파를 막거나 preventDefault), 창·메뉴가 열려 있을 때,
// 한글 조합 중, 다른 키와 함께 누른 경우에는 멈추지 않는다.
export const OVERLAY = "[role=dialog], [role=alertdialog], [role=menu], [role=listbox]";
/** 떠 있으면 창 단축키(⌘N·⌘W·⌘,)를 막는 것. 화면 일부만 덮는 옆 칸(data-side)은 빼서, 열어 둔 채로도 단축키가 듣는다(이슈 483) */
export const BLOCKS = OVERLAY.replace("[role=dialog]", "[role=dialog]:not([data-side])");

/** 키 입력이 시작될 때(capture) 묻는다: 이 Esc 를 달리 쓸 곳이 없는가(이슈 338).
 *  창·메뉴는 Esc 를 받자마자 닫혀 화면에서 사라지므로, 키가 window 까지 올라온 뒤에 찾으면 늦다.
 *  요청 입력창(data-esc-stop)이 아닌 입력 칸의 Esc 는 그 칸의 취소로 본다 */
export function escFree(e: KeyboardEvent, doc: Document = document): boolean {
  // 길게 눌러 되풀이되는 입력은 창이 닫힌 뒤에 와서 '아무것도 없을 때'처럼 보인다. 처음 누른 것만 본다
  if (e.key !== "Escape" || e.repeat) return false;
  if (doc.querySelector(OVERLAY)) return false;
  const el = e.target instanceof Element ? e.target : null;
  const field = el?.closest("input, textarea, select, [contenteditable]");
  return !field || !!field.closest("[data-esc-stop]");
}

export function escStops(e: KeyboardEvent, busy: boolean, active: boolean, doc: Document = document): boolean {
  if (e.key !== "Escape" || e.defaultPrevented || e.isComposing || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return false;
  if (!busy || !active) return false;
  return !doc.querySelector(OVERLAY);
}
