// 문제 알리기(이슈 160): 앱 버전·운영체제·최근 오류를 붙인 알림 글을 만든다.
// 경로 속 사용자 이름은 '~' 로 가린다. 글은 사용자가 보고 직접 붙여 넣는다(주소에 싣지 않음).

import type { Crash } from "../app";

export type ReportInput = { what: string; version: string; os: string; arch: string; errors: { at: number; text: string }[]; crashes?: Crash[] };

/** Calcifer 저장소(설정 › 정보의 GitHub 줄, 2026-12-21 사용자 요청) */
export const REPO_PAGE = "https://github.com/ESeungJun/calcifer";
export const ISSUE_PAGE = `${REPO_PAGE}/issues/new`;

/** 홈 폴더 경로의 사용자 이름을 가린다: /Users/이름/… → ~/…, C:\Users\이름\… → ~\… , /home/이름/… → ~/… */
export function maskHome(s: string): string {
  return s
    .replace(/\/Users\/[^/\s"'`]+/g, "~")
    .replace(/\/home\/[^/\s"'`]+/g, "~")
    .replace(/[A-Za-z]:\\Users\\[^\\\s"'`]+/gi, "~");
}

const two = (n: number) => String(n).padStart(2, "0");
const stamp = (ms: number) => {
  const d = new Date(ms);
  return `${d.getMonth() + 1}/${d.getDate()} ${two(d.getHours())}:${two(d.getMinutes())}`;
};

export function bugReport(r: ReportInput): string {
  // i18n-ok: 개발자에게 가는 깃허브 이슈 본문(한국어 저장소). 화면 언어와 상관없이 한 형식으로 받는다
  const what = r.what.trim() || "(무슨 일이 있었는지 적어 주세요)";
  const errs = r.errors.length ? r.errors.slice(-10).map((e) => `- ${stamp(e.at)} ${e.text}`).join("\n") : "- 없음"; // i18n-ok: 깃허브 이슈 본문(위와 같음)
  // 꺼진 기록이 있을 때만 절을 더한다(이슈 459)
  const crashes = (r.crashes ?? []).map((c) => `- ${stamp(c.at)} Calcifer ${c.version} ${c.place} ${c.what}`.trimEnd()).join("\n");
  const crashed = crashes ? `\n## 예기치 않게 꺼진 기록\n${crashes}\n` : ""; // i18n-ok: 깃허브 이슈 본문(위와 같음)
  return maskHome(
    // i18n-ok: 깃허브 이슈 본문(위와 같음)
    `## 무슨 일이 있었나요\n${what}\n\n## 환경\n- Calcifer ${r.version}\n- ${r.os} (${r.arch})\n\n## 최근 오류 알림\n${errs}\n${crashed}`,
  );
}
