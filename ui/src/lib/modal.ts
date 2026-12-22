// 창(role=dialog)의 키보드 초점(이슈 443, 427): 열면 창으로 초점을 옮기고, Tab 은 창 안에서만 돌고,
// 누른 버튼이 사라져 초점이 창 밖으로 가도 Esc·Tab 을 받는다. 닫히면 연 버튼으로 돌려준다.
// 창 위에 창(확인 상자 등)이 뜨면 맨 위 창만 키를 받는다.
const STOPS = 'button:not(:disabled), a[href], input:not(:disabled), textarea:not(:disabled), select:not(:disabled), summary, [tabindex]:not([tabindex="-1"])';

/** 떠 있는 창. 맨 뒤가 맨 위 */
const open: HTMLElement[] = [];

/** Svelte 액션: <div role="dialog" tabindex="-1" use:modal={닫기}>. 처음 초점은 안의 [data-first], 없으면 창 자체 */
export function modal(box: HTMLElement, onesc: () => void) {
  const at = document.activeElement;
  const opener = at instanceof HTMLElement && at !== document.body ? at : null;
  open.push(box);
  (box.querySelector<HTMLElement>("[data-first]") ?? box).focus();
  const top = () => open[open.length - 1] === box;

  function onkey(e: KeyboardEvent) {
    if (!top() || e.isComposing || e.defaultPrevented) return;
    if (e.key === "Escape") {
      e.preventDefault(); // 맥 전체 화면이 함께 풀리지 않게
      // 길게 눌러 되풀이된 Esc 로 겹친 창이 잇달아 닫히지 않게 처음 누른 것만 받는다
      if (!e.repeat) onesc();
      return;
    }
    if (e.key !== "Tab") return;
    const stops = [...box.querySelectorAll<HTMLElement>(STOPS)];
    const [first, last] = [stops[0], stops[stops.length - 1]];
    if (!first) return e.preventDefault();
    const now = document.activeElement;
    const inside = !!now && box.contains(now);
    if (e.shiftKey ? !inside || now === box || now === first : !inside || now === last) {
      e.preventDefault();
      (e.shiftKey ? last : first).focus();
      return;
    }
    // 맥 WebKit 의 Tab 은 기본 설정에서 버튼을 건너뛰어, 마지막 버튼에 닿기 전에 창 밖으로 나간다. 나갔으면 데려온다
    setTimeout(() => {
      if (top() && !box.contains(document.activeElement)) (e.shiftKey ? last : first).focus();
    });
  }
  window.addEventListener("keydown", onkey);
  return {
    update: (next: () => void) => void (onesc = next),
    destroy() {
      window.removeEventListener("keydown", onkey);
      const i = open.lastIndexOf(box);
      if (i >= 0) open.splice(i, 1);
      // 닫으면서 다른 곳(입력창 등)으로 초점을 옮겼으면 그대로 둔다
      if (document.activeElement && document.activeElement !== document.body) return;
      if (opener?.isConnected) opener.focus();
      else open[open.length - 1]?.focus();
    },
  };
}
