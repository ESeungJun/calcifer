// 웹사이트 대신 조작(이슈 148): 사용자가 쓴 사이트를 저장할 꼴(https://host)로. 규칙은 core browse::origin 과 같다
export const MAX_SITES = 20;

export function siteOrigin(input: string): string | null {
  const s = input.trim().replace(/\/+$/, "");
  const m = s.match(/^([a-z][a-z0-9+.-]*):\/\/(.*)$/i);
  const scheme = m ? m[1].toLowerCase() : "https";
  const rest = m ? m[2] : s;
  if (scheme !== "https" && scheme !== "http") return null;
  const host = rest.split(/[/?#]/)[0].toLowerCase();
  const ok =
    host.length > 0 &&
    host.length <= 253 &&
    /^[a-z0-9.\-:[\]]+$/.test(host) &&
    !host.startsWith(".") &&
    (host.includes(".") || host.startsWith("localhost"));
  return ok ? `${scheme}://${host}` : null;
}
