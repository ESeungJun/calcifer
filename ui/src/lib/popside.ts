// 누른 것 위아래 중 자리가 넓은 쪽으로 펼치기(이슈 483). 입력창이 화면 아래에도 가운데에도 놓이므로 방향을 미리 정할 수 없다
/** 탭 줄 높이와 여유. 이 위로는 펼치지 않는다 */
const TOP = 52;
export type Side = { down: boolean; max: number };

export function popSide(el: Element | null | undefined, want = 520): Side {
  if (!el) return { down: false, max: want };
  const r = el.getBoundingClientRect();
  const above = r.top - TOP;
  const below = window.innerHeight - r.bottom - 12;
  const down = above < want && below > above;
  return { down, max: Math.max(160, Math.min(want, down ? below : above)) };
}

/** 펼친 것의 바깥을 눌렀나. 누른 단추가 그 자리에서 다른 것으로 바뀌면 e.target 은 이미 화면에서 떨어져 closest 로는 바깥으로 읽힌다 */
export const outside = (e: Event, inside: string) => !e.composedPath().some((n) => n instanceof Element && n.matches(inside));
