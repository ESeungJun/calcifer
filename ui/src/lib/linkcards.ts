// 자주 쓰는 연결 카드(이슈 146·234). 주소는 각 서비스의 공식 안내에서 확인한 것만 둔다(2026-12-16 확인).
// 누르면 '연결 더하기'와 같은 길(link_add)로 더하고, 열쇠 칸은 비워 둬 화면이 채울 칸을 보인다.

import { tk } from "../i18n/index.svelte";

export type LinkCard = {
  name: string;
  title: string;
  /** 무엇을 할 수 있는지 한 줄 */
  what: string;
  /** 열쇠를 어디서 받는지 */
  key: string;
  /** link_add 에 그대로 넣을 설정 */
  config: string;
};

const http = (name: string, url: string) =>
  // i18n-ok: 엔진에 넘기는 설정 값. 엔진(connections.rs)이 <…> 를 채울 칸으로 찾는다
  JSON.stringify({ mcpServers: { [name]: { type: "http", url, headers: { Authorization: "Bearer <토큰>" } } } });

/** 열쇠 없이 브라우저 로그인으로 쓰는 연결(이슈 234) */
const oauth = (name: string, url: string) => JSON.stringify({ mcpServers: { [name]: { type: "http", url } } });

export const LINK_CARDS: LinkCard[] = [
  {
    name: "notion",
    title: "Notion",
    what: tk("페이지·데이터베이스를 찾고 읽어요. 만들기·고치기는 확인한 뒤에만 써요."),
    key: tk("필요 없어요. 더한 뒤 '브라우저로 로그인'을 눌러 Notion 계정으로 허락해 주세요"),
    config: oauth("notion", "https://mcp.notion.com/mcp"),
  },
  {
    name: "github",
    title: "GitHub",
    what: tk("저장소·이슈·PR 을 찾고 읽어요. 쓰기 도구는 확인한 뒤에만 써요."),
    key: tk("GitHub 설정 › Developer settings › Personal access tokens 에서 만든 토큰"),
    config: http("github", "https://api.githubcopilot.com/mcp/"),
  },
  {
    name: "linear",
    title: "Linear",
    what: tk("이슈·프로젝트를 찾고 읽어요. 만들기·고치기는 확인한 뒤에만 써요."),
    key: tk("Linear 설정 › API 에서 만든 개인 API 키"),
    config: http("linear", "https://mcp.linear.app/mcp"),
  },
];
