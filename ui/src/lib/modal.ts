// 창(role=dialog)의 키보드 초점(이슈 443, 427): 열면 창으로 초점을 옮기고, Tab 은 창 안의 칸을 차례로 돌고,
// 누른 버튼이 사라져 초점이 창 밖으로 가도 Esc·Tab 을 받는다. 닫히면 연 버튼으로 돌려준다.
// 창 위에 창(확인 상자 등)이 뜨면 맨 위 창만 키를 받는다.
import { OVERLAY } from "./escstop";

const STOPS = 'button:not(:disabled), a[href], input:not(:disabled), textarea:not(:disabled), select:not(:disabled), summary, [tabindex]:not([tabindex="-1"])';

/** 떠 있는 창과 닫힌 뒤 초점이 돌아갈 곳. 맨 뒤가 맨 위 */
type Entry = { box: HTMLElement; back: HTMLElement | null };
const open: Entry[] = [];
const isAsk = (e: Entry) => e.box.getAttribute("role") === "alertdialog";

/** 화면을 덮는 창이 떠 있나. 창 아래 화면(변경 확인·입력창)이 초점을 가져가기 전에 본다 */
export const covered = (): boolean => open.length > 0;
/** 이 칸이 맨 위 창 안에 있나. 자료를 다 읽은 뒤 초점을 옮기기 전에 본다 */
export const onTop = (el: Element | null | undefined): boolean => !!el && !!open.at(-1)?.box.contains(el);

/** 메뉴 항목을 누르면 항목이 창보다 먼저 사라진다. 메뉴를 연 버튼(바로 앞 요소)에 초점을 먼저 돌려 둬, 그 창이 닫힐 때 돌아갈 곳이 있게 한다 */
export function toMenuButton(e: Event) {
  const button = (e.currentTarget as Element).previousElementSibling;
  if (button instanceof HTMLElement) button.focus({ preventScroll: true });
}

/** Tab 으로 갈 칸. 라디오 묶음은 고른 것 하나만(묶음 안은 화살표로 옮긴다) */
function stopsOf(box: HTMLElement): HTMLElement[] {
  const all = [...box.querySelectorAll<HTMLElement>(STOPS)];
  const group = (el: HTMLElement) => (el instanceof HTMLInputElement && el.type === "radio" && el.name ? el.name : null);
  return all.filter((el) => {
    // 화살표로 옮기는 묶음(탭·메뉴)은 지금 것 하나만 지난다(이슈 483)
    if (el.getAttribute("tabindex") === "-1") return false;
    const name = group(el);
    if (!name) return true;
    const same = all.filter((x) => group(x) === name) as HTMLInputElement[];
    return el === (same.find((x) => x.checked) ?? same[0]);
  });
}

/** 다음(이전) 칸으로. 접힌 '자세히' 안처럼 보이지 않는 칸은 초점을 받지 않으니 건너뛴다 */
function step(box: HTMLElement, from: Element | null, back: boolean) {
  const stops = stopsOf(box);
  const n = stops.length;
  let at = stops.findIndex((x) => x === from);
  if (at < 0) at = back ? 0 : -1;
  for (let i = 0; i < n; i++) {
    at = (at + (back ? -1 : 1) + n) % n;
    stops[at].focus();
    if (document.activeElement === stops[at]) return;
  }
}

/** Svelte 액션: <div role="dialog" tabindex="-1" use:modal={닫기}>. 처음 초점은 안의 [data-first], 없으면 창 자체.
 *  side: 화면 일부만 덮는 칸(좁은 창의 오른쪽 패널, 이슈 483). 늘 다른 창 아래에 두고, 초점이 이 칸 밖(왼쪽 목록 등)에 있으면 키를 받지 않는다 */
export function modal(box: HTMLElement, onesc: () => void, side = false) {
  const at = document.activeElement;
  const me: Entry = { box, back: at instanceof HTMLElement && at !== document.body ? at : null };
  // 확인 상자는 늘 다른 창 위에 보인다(z-index). 확인 상자가 떠 있는 동안 열린 창은 그 아래로 넣고 초점을 빼앗지 않는다
  const above = side ? (open.length ? 0 : -1) : isAsk(me) ? -1 : open.findIndex(isAsk);
  if (above < 0) {
    open.push(me);
    (box.querySelector<HTMLElement>("[data-first]") ?? box).focus({ preventScroll: true });
  } else {
    me.back = open[above].back;
    open[above].back = box;
    open.splice(above, 0, me);
  }
  const top = () => open.at(-1) === me;

  // 키를 처리하는 사이 글 칸이나 메뉴가 먼저 사라질 수 있어(이름 바꾸기, 새 시도), 누른 순간의 모습을 미리 봐 둔다
  let ours = true;
  let field = false;
  function peek() {
    const now = document.activeElement;
    const popup = [...document.querySelectorAll(OVERLAY)].some((el) => !box.contains(el) && !el.contains(box));
    ours = !popup && (!now || now === document.body || box.contains(now));
    field = !!now && box.contains(now) && !!now.closest("input, textarea, select");
  }
  if (side) window.addEventListener("keydown", peek, true);

  function onkey(e: KeyboardEvent) {
    if (!ours) return;
    if (!top() || e.isComposing || e.keyCode === 229 || e.defaultPrevented) return;
    if (e.key === "Escape") {
      e.preventDefault(); // 맥 전체 화면이 함께 풀리지 않게
      // 길게 눌러 되풀이된 Esc 로 겹친 창이 잇달아 닫히지 않게 처음 누른 것만 받는다
      if (e.repeat) return;
      // 옆 칸에서 글을 적던 중이면 첫 Esc 는 그 칸에서 나오기만 한다
      if (field) box.focus({ preventScroll: true });
      else onesc();
      return;
    }
    // 창을 연 Enter 를 길게 눌러도 새로 뜬 창의 버튼이 이어서 눌리지 않게
    if (e.key === "Enter" && e.repeat && document.activeElement instanceof HTMLButtonElement) return e.preventDefault();
    if (e.key !== "Tab" || e.ctrlKey || e.metaKey) return;
    const now = document.activeElement;
    // 시각 칸은 안에서 시·분을 Tab 으로 옮긴다. 칸을 벗어난 뒤에만 다음 칸을 고른다
    if (now instanceof HTMLInputElement && /^(time|date)/.test(now.type) && box.contains(now)) {
      setTimeout(() => {
        if (top() && document.activeElement !== now) step(box, now, e.shiftKey);
      });
      return;
    }
    // 맥 WebKit 의 Tab 은 기본 설정에서 버튼을 건너뛰어 주 버튼에 닿지 못하거나 창 밖으로 나간다. 다음 칸을 직접 고른다
    e.preventDefault();
    step(box, now, e.shiftKey);
  }
  window.addEventListener("keydown", onkey);
  return {
    update: (next: () => void) => void (onesc = next),
    destroy() {
      window.removeEventListener("keydown", onkey);
      window.removeEventListener("keydown", peek, true);
      const i = open.indexOf(me);
      const over = open[i + 1];
      open.splice(i, 1);
      // 위에 창이 남아 있으면 돌아갈 곳만 물려준다
      if (over) {
        if (!over.back || box.contains(over.back)) over.back = me.back;
        return;
      }
      // 닫으면서 다른 곳(입력창 등)으로 초점을 옮겼으면 그대로 둔다
      if (document.activeElement && document.activeElement !== document.body) return;
      if (me.back?.isConnected) me.back.focus();
      else open.at(-1)?.box.focus();
    },
  };
}
