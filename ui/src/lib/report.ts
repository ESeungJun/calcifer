// 문제 알리기(이슈 160): 앱 버전·운영체제·최근 오류를 붙인 알림 글을 만든다.
// 경로 속 사용자 이름은 '~' 로 가린다. 글은 사용자가 보고 직접 붙여 넣는다(주소에 싣지 않음).

export type ReportInput = { what: string; version: string; os: string; arch: string; errors: { at: number; text: string }[] };

export const ISSUE_PAGE = "https://github.com/ESeungJun/calcifer/issues/new";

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
  const what = r.what.trim() || "(무슨 일이 있었는지 적어 주세요)";
  const errs = r.errors.length ? r.errors.slice(-10).map((e) => `- ${stamp(e.at)} ${e.text}`).join("\n") : "- 없음";
  return maskHome(
    `## 무슨 일이 있었나요\n${what}\n\n## 환경\n- Calcifer ${r.version}\n- ${r.os} (${r.arch})\n\n## 최근 오류 알림\n${errs}\n`,
  );
}
