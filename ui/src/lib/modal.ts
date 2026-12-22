// 창(role=dialog)의 키보드 초점(이슈 443): 열면 창으로 초점을 옮기고, Tab 은 창 안에서만 돌고,
// 누른 버튼이 사라져 초점이 창 밖으로 가도 Esc·Tab 을 받는다. 닫히면 연 버튼으로 돌려준다.
const STOPS = 'button:not([disabled]), a[href], input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** Svelte 액션: <div role="dialog" tabindex="-1" use:modal={닫기}> */
export function modal(box: HTMLElement, onesc: () => void) {
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  box.focus();

  function onkey(e: KeyboardEvent) {
    if (e.isComposing || e.defaultPrevented) return;
    const at = document.activeElement;
    // 이 창 위에 다른 창(확인 상자 등)이 떠 초점이 거기 있으면 그쪽이 받는다
    if (at && !box.contains(at) && at.closest("[role=dialog], [role=alertdialog]")) return;
    if (e.key === "Escape") return onesc();
    if (e.key !== "Tab") return;
    const stops = [...box.querySelectorAll<HTMLElement>(STOPS)];
    const [first, last] = [stops[0], stops[stops.length - 1]];
    if (!first) return e.preventDefault();
    const out = !at || !box.contains(at) || at === box;
    if (e.shiftKey ? out || at === first : !box.contains(at) || at === last) {
      e.preventDefault();
      (e.shiftKey ? last : first).focus();
    }
  }
  window.addEventListener("keydown", onkey);
  return {
    update: (next: () => void) => void (onesc = next),
    destroy() {
      window.removeEventListener("keydown", onkey);
      if (opener?.isConnected && (!document.activeElement || document.activeElement === document.body)) opener.focus();
    },
  };
}
