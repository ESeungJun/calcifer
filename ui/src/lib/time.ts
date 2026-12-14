// 지난 시각을 짧게(방금 · n분 전 · n시간 전 · n일 전 · 날짜). at·now 는 유닉스 초.
export function ago(at: number, now: number): string {
  const s = Math.max(0, now - at);
  if (s < 60) return "방금";
  if (s < 3600) return `${Math.floor(s / 60)}분 전`;
  if (s < 86400) return `${Math.floor(s / 3600)}시간 전`;
  if (s < 86400 * 7) return `${Math.floor(s / 86400)}일 전`;
  const d = new Date(at * 1000);
  const same = new Date(now * 1000).getFullYear() === d.getFullYear();
  return same ? `${d.getMonth() + 1}월 ${d.getDate()}일` : `${d.getFullYear()}년 ${d.getMonth() + 1}월 ${d.getDate()}일`;
}

/** ISO 시각 글자를 유닉스 초로. 못 읽으면 0 */
export function isoSec(iso: string): number {
  const t = Date.parse(iso);
  return Number.isNaN(t) ? 0 : Math.floor(t / 1000);
}
