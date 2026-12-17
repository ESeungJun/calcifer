// Esc 로 멈추기(이슈 326): 이 키 입력이 지금 일을 멈추라는 뜻인지 가린다.
// 다른 것이 Esc 를 먼저 쓴 경우(확인 상자·@ 목록은 전파를 막거나 preventDefault), 창·메뉴가 열려 있을 때,
// 한글 조합 중, 다른 키와 함께 누른 경우에는 멈추지 않는다.
export function escStops(e: KeyboardEvent, busy: boolean, active: boolean, doc: Document = document): boolean {
  if (e.key !== "Escape" || e.defaultPrevented || e.isComposing || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return false;
  if (!busy || !active) return false;
  return !doc.querySelector("[role=dialog], [role=alertdialog], [role=menu], [role=listbox]");
}
