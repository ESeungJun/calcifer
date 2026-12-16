// 지난 시각을 짧게(방금 · n분 전 · n시간 전 · n일 전 · 날짜). at·now 는 유닉스 초.
import { t } from "../i18n/index.svelte";

export function ago(at: number, now: number): string {
  const s = Math.max(0, now - at);
  if (s < 60) return t("방금");
  if (s < 3600) return t("{n}분 전", { n: Math.floor(s / 60) });
  if (s < 86400) return t("{n}시간 전", { n: Math.floor(s / 3600) });
  if (s < 86400 * 7) return t("{n}일 전", { n: Math.floor(s / 86400) });
  const d = new Date(at * 1000);
  const same = new Date(now * 1000).getFullYear() === d.getFullYear();
  const md = { m: d.getMonth() + 1, d: d.getDate() };
  return same ? t("{m}월 {d}일", md) : t("{y}년 {m}월 {d}일", { ...md, y: d.getFullYear() });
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
  const hm = { h: h % 12 || 12, m: String(d.getMinutes()).padStart(2, "0") };
  const clock = h < 12 ? t("오전 {h}:{m}", hm) : t("오후 {h}:{m}", hm);
  const day = sameDay(d, today) ? todayWord : sameDay(d, tomorrow) ? t("내일") : t("{m}월 {d}일", { m: d.getMonth() + 1, d: d.getDate() });
  return day ? `${day} ${clock}` : clock;
}

export function upcoming(at: number, now: number): string {
  const left = Math.max(0, at - now);
  // 분을 먼저 올림해 나눈다("1시간 60분 뒤"가 나오지 않게, 코드 리뷰)
  const total = Math.ceil(left / 60);
  const hours = Math.floor(total / 60);
  const mins = total % 60;
  const rel =
    left < 60 ? t("곧")
    : hours >= 24 ? t("{n}일 뒤", { n: Math.floor(hours / 24) })
    : hours && mins ? t("{h}시간 {m}분 뒤", { h: hours, m: mins })
    : hours ? t("{n}시간 뒤", { n: hours })
    : t("{n}분 뒤", { n: mins });
  return t("{clock}({rel})", { clock: clockAt(at, now, t("오늘")), rel });
}
