// 자주 쓰는 연결 카드(이슈 146·234). 주소는 각 서비스의 공식 안내에서 확인한 것만 둔다(2026-12-16 확인).
// 누르면 '연결 추가'와 같은 길(link_add)로 더하고, 열쇠 칸은 비워 둬 화면이 채울 칸을 보인다.

import { t, tk } from "../i18n/index.svelte";

export type LinkCard = {
  name: string;
  title: string;
  /** 무엇을 할 수 있는지 한 줄 */
  what: string;
  /** 열쇠를 어디서 받는지 */
  key: string;
  /** link_add 에 그대로 넣을 설정 */
  config: string;
  /** 열쇠를 직접 만들어 넣어야 하는 연결의 순서 안내(이슈 325). 길은 각 서비스 공식 안내에서 확인한 것(2026-12-17) */
  guide?: {
    /** 열쇠를 만드는 페이지 */
    url: string;
    /** 그 페이지를 여는 버튼 이름 */
    open: string;
    steps: string[];
    /** 붙여 넣은 열쇠의 꼴이 맞는지. 꼴이 공개된 서비스만 둔다 */
    check?: (value: string) => boolean;
    /** 꼴이 다를 때 보일 말 */
    bad?: string;
  };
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
    what: tk("페이지·데이터베이스를 찾고 읽어요. 만들기·수정은 확인한 뒤에만 써요."),
    key: tk("토큰 없이 Notion 계정의 브라우저 로그인으로 연결해요."),
    config: oauth("notion", "https://mcp.notion.com/mcp"),
  },
  {
    name: "github",
    title: "GitHub",
    what: tk("저장소·이슈·PR 을 찾고 읽어요. 쓰기 도구는 확인한 뒤에만 써요."),
    key: tk("GitHub 설정 › Developer settings › Personal access tokens 에서 만든 토큰"),
    config: http("github", "https://api.githubcopilot.com/mcp/"),
    guide: {
      url: "https://github.com/settings/personal-access-tokens",
      open: tk("GitHub 토큰 페이지 열기"),
      steps: [
        tk("아래 버튼으로 GitHub 의 토큰 페이지를 열어요. (GitHub › Settings › Developer settings › Personal access tokens › Fine-grained tokens)"),
        tk("'Generate new token' 을 누르고 이름과 만료일을 정해요."),
        tk("'Repository access' 에서 AI 가 봐도 되는 저장소만 골라요."),
        tk("'Permissions' 에서 맡길 일에 필요한 것만 켜요. 읽기만 맡기려면 Contents·Issues·Pull requests 를 'Read-only' 로, 이슈·PR 을 쓰게 하려면 그 항목만 'Read and write' 로 해요."),
        tk("만든 토큰(github_pat_ 로 시작)을 복사해 '연결한 도구'의 GitHub 줄 칸에 붙여 넣고 '저장', '연결 확인'을 차례로 눌러요. 토큰은 만든 직후 한 번만 보여요."),
      ],
      check: (v) => /^(github_pat_|gh[pousr]_)[A-Za-z0-9_]+$/.test(v),
      bad: tk("GitHub 토큰은 github_pat_ 나 ghp_ 로 시작해요. 복사한 글에 다른 글자가 섞이지 않았는지 확인해 주세요."),
    },
  },
  {
    name: "linear",
    title: "Linear",
    what: tk("이슈·프로젝트를 찾고 읽어요. 만들기·수정은 확인한 뒤에만 써요."),
    key: tk("Linear 설정 › API 에서 만든 개인 API 키"),
    config: http("linear", "https://mcp.linear.app/mcp"),
    guide: {
      url: "https://linear.app/settings/account/security",
      open: tk("Linear 설정 열기"),
      steps: [
        tk("아래 버튼으로 Linear 의 'Security & access' 설정을 열어요. (Settings › Account › Security & Access)"),
        tk("'Personal API keys' 에서 새 키를 만들어요. 읽기만 맡기려면 권한을 'Read' 만 켜요."),
        tk("만든 키를 복사해 '연결한 도구'의 Linear 줄 칸에 붙여 넣고 '저장', '연결 확인'을 차례로 눌러요."),
      ],
    },
  },
];

/** 그 이름의 연결에 열쇠 안내가 있으면 돌려준다(연결한 도구 줄에서 쓴다) */
const bare = (url: string) => url.replace(/\/+$/, "");
/** 카드 설정에 적힌 서버 주소 */
const urlOf = (c: LinkCard): string => {
  const servers = (JSON.parse(c.config) as { mcpServers: Record<string, { url?: string }> }).mcpServers;
  return Object.values(servers)[0]?.url ?? "";
};

/** 그 연결에 열쇠 안내가 있으면 돌려준다(연결한 도구 줄에서 쓴다).
 *  이름뿐 아니라 주소도 카드의 공식 주소와 같아야 한다: 이름만 같은 다른 서버에 공식 토큰 안내를 붙이면
 *  진짜 토큰을 그 서버에 넣게 만든다(이슈 338) */
export const cardOf = (name: string, address: string, kind: string) =>
  // 주소 연결만: 프로그램을 실행하는 연결은 실행 파일 이름을 주소처럼 적을 수 있다
  LINK_CARDS.find((c) => kind === "http" && c.name === name && !!address && bare(urlOf(c)) === bare(address));
export const guideOf = (name: string, address: string, kind: string) => cardOf(name, address, kind)?.guide;

/** 글 안에 잘 알려진 토큰 꼴이 있는지(이슈 348). 앞뒤에 조사·문장 부호가 붙어도 찾는다. 엔진(connections.rs token_like)과 같은 식 */
export const tokenLike = (text: string) => /(github_pat_|gh[pousr]_|lin_api_)[A-Za-z0-9_]{16,}/.test(text);

/** 연결 도우미 대화(이슈 348)에서 AI 에게 알려 줄 그 연결의 사실. 확인해 둔 카드 내용만 담고 비밀 값은 없다.
 *  카드 안내의 마지막 단계(설정 화면에 붙여 넣기)는 대화의 연결 칸에 넣는 말로 바꾼다 */
export function helperFacts(c: LinkCard): string {
  const lines = [t("연결 이름: {title}", { title: c.title }), t("이 연결로 할 수 있는 일: {what}", { what: t(c.what) })];
  if (c.guide) {
    const steps = c.guide.steps.slice(0, -1).map((s) => t(s));
    steps.push(t("만든 토큰을 복사해 이 대화 입력창 위 연결 칸에 붙여 넣고 '저장하고 확인'을 눌러요. 토큰은 만든 직후 한 번만 보여요."));
    lines.push(
      t("연결 방식: 사용자가 토큰을 만들어 연결 칸에 넣어요."),
      t("토큰을 만드는 페이지: {url} (연결 칸의 '{open}' 버튼을 누르면 열려요)", { url: c.guide.url, open: t(c.guide.open) }),
      t("순서(여기서 '아래 버튼'는 연결 칸의 '{open}' 버튼이에요):", { open: t(c.guide.open) }),
      ...steps.map((s, i) => `${i + 1}. ${s}`),
    );
  } else {
    lines.push(t("연결 방식: 토큰 없이 브라우저 로그인으로 연결해요. 연결 칸의 '브라우저로 로그인'을 누르면 로그인 창이 열리고, 계정으로 허용하면 끝나요."));
  }
  return lines.join("\n");
}
