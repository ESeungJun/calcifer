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

/** 앞으로 올 시각을 "오늘 오후 3:10(2시간 10분 뒤)" 꼴로. at·now 는 유닉스 초 */
/** 앞으로 올 시각을 짧게: "오후 4:56", "내일 오후 4:56", "12월 18일 오후 4:56" */
export function clockAt(at: number, now: number, todayWord = ""): string {
  const d = new Date(at * 1000);
  const today = new Date(now * 1000);
  const tomorrow = new Date((now + 86400) * 1000);
  const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();
  const h = d.getHours();
  const clock = `${h < 12 ? "오전" : "오후"} ${h % 12 || 12}:${String(d.getMinutes()).padStart(2, "0")}`;
  const day = sameDay(d, today) ? todayWord : sameDay(d, tomorrow) ? "내일" : `${d.getMonth() + 1}월 ${d.getDate()}일`;
  return day ? `${day} ${clock}` : clock;
}

export function upcoming(at: number, now: number): string {
  const left = Math.max(0, at - now);
  // 분을 먼저 올림해 나눈다("1시간 60분 뒤"가 나오지 않게, 코드 리뷰)
  const total = Math.ceil(left / 60);
  const hours = Math.floor(total / 60);
  const mins = total % 60;
  const rel = left < 60 ? "곧" : hours >= 24 ? `${Math.floor(hours / 24)}일 뒤` : hours ? `${hours}시간${mins ? ` ${mins}분` : ""} 뒤` : `${mins}분 뒤`;
  return `${clockAt(at, now, "오늘")}(${rel})`;
}
