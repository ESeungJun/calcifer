// 화면이 Rust 쪽 명령을 부르는 곳. 명령 이름은 src-tauri/src/lib.rs·commands.rs 와 맞춘다.
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n/index.svelte";

export type Crash = { at: number; version: string; place: string; what: string };
export type AppInfo = { version: string; data_dir: string | null; os: string; arch: string; crashes?: Crash[] };
export type Status = "idle" | "running" | "waiting" | "queued" | "unread" | "failed";
export type ServiceId = "Claude Code" | "Codex" | "Gemini CLI";
/** 서비스 종류(아이콘·사용량 칸 키). 기록의 서비스 이름에서도 고른다 */
export type ServiceKind = "claude" | "codex" | "gemini";
export const svcKind = (name: string): ServiceKind => (/gemini/i.test(name) ? "gemini" : /codex/i.test(name) ? "codex" : "claude");
/** 요금제 한도(5시간·주간)를 알려 주는 서비스인지. Gemini CLI 는 알려 주지 않는다(이슈 253) */
export const hasLimits = (id: ServiceId) => id !== "Gemini CLI";
export type Readiness = "ready" | "missing" | "logged_out" | "unknown";
/** 더한 계정(이슈 252). 기본 계정은 목록에 없고 null 로 부른다 */
export type Account = { id: string; service: ServiceId; name: string };
/** 계정을 여러 개 둘 수 있는 서비스인지. Gemini CLI 는 설정 폴더를 바꾸는 수단이 없다 */
export const multiAccount = (id: ServiceId) => id !== "Gemini CLI";
/** 설치·로그인 진행 자리: 서비스, 더한 계정이면 `서비스#id` */
export const setupKey = (service: ServiceId, account?: string | null) => (account ? `${service}#${account}` : service);
/** 사용량 한도 이름: 엔진의 usage_key 와 같게 `claude`, 더한 계정은 `claude@id` */
export const limitKey = (service: ServiceId, account?: string | null) => (account ? `${svcKind(service)}@${account}` : svcKind(service));

/** 대화 내용 검색 결과(#120 P1-7): 대화마다 처음 맞은 자리와 미리보기 */
export type Hit = { id: string; index: number; snippet: string; count: number };
/** 목록·탭에 그릴 상태: 쉬는 대화에 고를 것이 있으면 그것을 먼저 알린다(굵은 글씨는 status 의 새 답 그대로) */
export const shownStatus = (r: { status: Status; pick?: boolean }): Status | "pick" =>
  r.pick && (r.status === "idle" || r.status === "unread") ? "pick" : r.status;
export type RowLive = { stage: string; step: number; steps: number; started: number };
export type Row = {
  id: string;
  folder: string;
  folder_name: string;
  title: string;
  status: Status;
  /** 마지막 답이 보기를 내고 고르기를 기다린다(이슈 303) */
  pick?: boolean;
  /** 마지막 내 요청의 "서비스, 모델, 수준". 요청이 없으면 빈 글자 */
  meta: string;
  /** 마지막으로 보내거나 끝난 시각(유닉스 초, 모르면 0) */
  updated: number;
  live: RowLive | null;
  /** 기록을 남기지 않는 대화(이슈 136) */
  secret?: boolean;
  /** 딸린 대화(여러 안 받기·나눠 맡기기, 이슈 327): 갈라져 나온 대화 id */
  parent?: string | null;
  /** 딸린 대화가 속한 원래 폴더·그 이름·붙인 이름("안 1"). 목록은 이 폴더 아래에 보인다 */
  origin?: string | null;
  origin_name?: string | null;
  label?: string | null;
  /** 저장 기록이 있는 폴더인지 */
  repo?: boolean;
  /** Claude 데스크톱 앱 세션의 복사본(이슈 407) */
  desktop?: boolean;
};
/** 작업 내역 한 줄. 하위 에이전트는 호출 번호(id)와 끝났는지(done)를 함께 든다(#132) */
export type Activity = { kind: string; detail: string; id?: string; done?: boolean };
/** 안전 점검을 한 AI(Rust check::By). instead: 만든 AI 가 대신한 때 고른 AI 와 까닭 */
export type By = {
  service: string;
  instead?: { service: string; why: "secret" | "source" | "policy" | "used" | "gone" | "address" | "folder" | "failed"; note?: string } | null;
  /** 한도 뒤 점검만 이어받은 차례 */
  taken?: boolean;
  /** 이어받은 차례에서, 앞에서 파일을 만든 AI */
  maker?: string;
};
/** 점검에서 나온 것에 대한 만든 AI 의 의견(Rust check::Opinion). fix 는 fixes 의 자리, 답하지 않은 것은 없다 */
export type Opinion = { service: string; views: { fix: number; agree: boolean; why: string }[] };
export type StageLog = {
  stage: string;
  seconds: number;
  tokens: number;
  cost: number;
  items: Activity[];
  denied: string[];
  failed: boolean;
  /** 안전 점검을 누가 했는지(이슈 482). 다른 단계·예전 기록에는 없다 */
  by?: By | null;
};
// read: 내 요청의 첨부를 AI 가 열어 봤는지(이슈 139). 일이 끝나기 전에는 없다
export type FileRef = { path: string; name: string; image: boolean; page: boolean; read?: boolean; unreadable?: boolean };
/** AI 가 내용을 못 읽는 문서 형식(crates/calcifer-core/src/office.rs UNREADABLE 과 같게, cargo 시험이 맞춰 봐요) */
export const UNREADABLE = ["hwp", "hwpx", "xls", "doc", "ppt", "key", "numbers", "pages", "odt", "ods", "odp"];
export type Change = { tag: "new" | "mod" | "del"; path: string; /** 새로 만들었지만 되돌리거나 지워서 지금은 없음(이슈 469) */ gone?: boolean };
export type View = {
  kind: "mine" | "answer" | "plan" | "report" | "log" | "summary" | "note" | "memory" | "error" | "revert" | "limit" | "review" | "recalled" | "handoff" | "opinion";
  title: string;
  body: string;
  html: string | null;
  meta: string;
  files: FileRef[];
  log: StageLog | null;
  head: string;
  changes: Change[];
  more: string;
  /** 기록 안 자리(다시 보내기·판 바꾸기) */
  index: number;
  /** 내 요청의 판 수(1이면 판 없음)와 지금 보이는 판(0부터) */
  versions: number;
  at: number;
  /** AI 가 고르라고 낸 보기(#120 P1-3). 예전 장면 자료에는 없을 수 있다 */
  choices?: string[];
  /** 변경 계획이 지우겠다고 한 파일(이슈 140) */
  deletes?: string[];
  /** 변경 계획이 돌리겠다고 한 명령과 쉬운 설명(이슈 150) */
  runs?: { cmd: string; why: string }[];
  /** 변경 계획이 연결한 도구로 하겠다고 한 일(이슈 452) */
  outs?: string[];
  /** 목록이 길어 카드에 싣지 못해 하지 않는 일 수 */
  outs_left?: number;
  /** 안전을 위해 카드에서 뺀 명령 수 */
  runs_dropped?: number;
  /** 보안 검토가 꼽은 고칠 것(이슈 149) */
  fixes?: string[];
  /** 목록이 길어 카드에 못 실은 고칠 것 수 */
  fixes_left?: number;
  /** 참고한 지난 대화 [id, 제목](이슈 138, kind "recalled") */
  recalled?: [string, string][];
  /** 아는 오류의 까닭과 할 일(이슈 483). 예전 장면 자료에는 없을 수 있다 */
  fault?: { cause: "login" | "network" | "model" | "credit" | "busy" | "old" | "stop"; title: string; todo: string; raw: string } | null;
  /** 한도로 멈춘 일을 이어받은 차례의 표시(이슈 481, kind "handoff") */
  handoff?: Handed | null;
  /** 점검한 AI 가 고칠 것이 없다고 적음(이슈 482) */
  fixes_none?: boolean;
  /** 만든 AI 의 의견(이슈 482, kind "opinion") */
  opinion?: Opinion | null;
};
/** 이어받는 방법: 같은 요청 다시 보내기·남은 일 이어 하기·안전 점검만 */
export type CarryKind = "resend" | "continue" | "check";
/** 누가 멈춰서 언제 이어받았는지(Rust view::Handed). auto 는 묻지 않고 넘긴 것 */
export type Handed = { kind: CarryKind; from: string; auto: boolean; at: number };
/** 이어 할 수 있는 한도 카드와 지금 상태(Rust handoff::Resume): 바꾸기 전·바꾸던 중·안전 점검만 남음·되돌림 */
export type Resume = { card: number; kind: CarryKind; state: "before" | "changed" | "check" | "reverted" };
/** 이 대화에서만 쓰는 AI(이슈 481). until 은 원래 AI 가 풀리는 시각 */
export type ChatAi = { service: ServiceId; account: string | null; from: string; until: number | null };
/** 이어받을 수 있는 AI 와 고른 계정 */
export type Target = { service: ServiceId; account: string | null };
/** connect: 버튼으로 낼 AI 가 없지만 연결하면 쓸 수 있는 AI 가 있다 */
export type HandoffTargets = {
  ready: Target[]; connect: boolean;
  /** 이 일에서 먼저 한도에 걸린 다른 AI 들이 풀리는 시각 */
  resting?: { service: ServiceId; at: number }[];
};
export type Live = {
  status: Status;
  stage: string;
  step: number;
  steps: number;
  activities: Activity[];
  note: string;
  plan: string[];
  /** 시작을 고르면 '확인한 뒤에만' 연결 도구도 열리는지(꼼꼼히, 이슈 452) */
  tools?: boolean;
  /** 자동으로 넘기는 중이면 넘겨받을 AI(이슈 481). 아직 보내지 않았고 취소할 수 있다 */
  handing?: ServiceId | null;
  /** 만든 AI 가 아닌 AI 가 안전 점검을 하면(할 예정이면) 그 이름(이슈 482) */
  checker?: ServiceId | null;
  /** 점검에서 나온 것을 묻고 있는 만든 AI(이슈 482) */
  asking?: ServiceId | null;
  /** '믿고 맡기기'인데 계획을 보여 주는 까닭: 앞 점검에서 지적한 다른 AI(이슈 482) */
  wary?: string | null;
  started: number;
};
export type Conversation = {
  id: string;
  /** 도구 연결 도우미 대화면 그 연결 이름(이슈 348) */
  helper?: string | null;
  folder: string;
  folder_name: string;
  folder_ok: boolean;
  title: string;
  draft: string;
  attaching: string[];
  messages: View[];
  live: Live | null;
  can_revert: boolean;
  /** '변경 되돌리기'를 붙일 요약 메시지 자리, 없으면 null(#211 리뷰). 예전 장면 자료에는 없을 수 있다 */
  last_card?: number | null;
  /** 앞선 변경 시점으로 되돌릴 수 있는 변경 요약 자리(이슈 210). 예전 장면 자료에는 없을 수 있다 */
  earlier?: number[];
  marks: [string[], string[]];
  /** 한도로 멈춘 일을 이어 할 수 있는 카드(이슈 481). 없거나 일하는 중이면 null */
  resume?: Resume | null;
  ai?: ChatAi | null;
  /** 일하는 중에 맡겨 둔 다음 요청(이슈 208). 예전 장면 자료에는 없을 수 있다 */
  queued?: QueueView;
  /** 기록을 남기지 않는 대화(이슈 136): 탭을 닫거나 앱을 끄면 사라져요 */
  secret?: boolean;
  /** 대화 길이 단계(이슈 131): 0 짧음, 1 길어지는 중, 2 앞부분을 AI 가 못 봄 */
  length?: number;
  /** 맥락으로 넘길 지난 기록 글자 수와 한도(대화 상태 칸, 이슈 300). 예전 장면 자료에는 없을 수 있다 */
  context?: [number, number];
  /** 따로 된 작업 공간의 대화(이슈 144): 이름("안 1")과 원래 폴더 */
  workspace?: { label: string; origin: string; origin_name: string } | null;
};
/** 작업 공간에서 원래 폴더에 넣을 파일(이슈 144). conflict: 원래 폴더의 같은 파일도 그사이 바뀜 */
export type SpaceFile = { path: string; kind: "added" | "modified" | "removed"; conflict: boolean };
export type SpacePlan = { files: SpaceFile[]; origin_name: string };
/** 쓰던 도구에서 찾은 대화(이슈 160) */
export type ImportFound = { key: string; tool: ServiceId; title: string; when: number; asks: number };
/** 대화에 붙인 다른 폴더(이슈 178) */
export type Linked = { path: string; name: string };
/** 클라우드로 넘긴 일 하나(이슈 157). url 은 엔진이 ID 로 만든 claude.ai 주소 */
export type Handoff = { id: string; url: string; at: number; task: string; branch: string };
export type CloudState = { problems: string[]; record: boolean; login: boolean; branch: string | null; web: string | null; list: Handoff[] };
/** 클라우드가 GitHub 에 올린 갈래(claude/…). at 은 초 */
export type CloudBranch = { name: string; at: number; subject: string; current: boolean };
/** 폴더마다 맡긴 일과 그 대화(이슈 178) */
export type RouteJob = { folder: string; chat: string };
/** 켜져 있는 에뮬레이터·시뮬레이터·폰(이슈 152) */
export type PhoneDevice = { kind: "android" | "ios"; id: string; name: string };
/** 나눠 맡긴 일 하나와 그 대화(이슈 145) */
export type SplitJob = { title: string; chat: string };
export type SpaceApplied = { written: number; removed: number; skipped: number; kept: string | null };
/** 맡겨 둔 요청(Rust run::QueueView). held 면 앞 일이 실패·중지돼 저절로 보내지 않는다 */
export type QueueView = { items: { text: string; files: number }[]; held: boolean };
/** 모델 고르기 칸. hint 는 고르기 전에 보여 주는 쉬운 설명(이슈 133) */
export type Choice = { label: string; value: string | null; hint?: string | null };
export type ServiceInfo = { id: ServiceId; name: string; login: string; guide: string; /** 대화와 파일을 받는 회사(이슈 481) */ company?: string; /** 묻지 않고 보내도 되는지(이슈 482) */ unasked?: boolean; /** 안전 점검에 부를 수 있는지 */ direct?: boolean };
/** 서비스 하나의 설치·로그인 진행(이슈 124). 엔진이 서비스마다 하나만 두고 "setup" 이벤트로 알린다 */
export type SetupState = {
  phase: "idle" | "installing" | "logging";
  step: string;
  /** 지금 단계에서 설치를 취소할 수 있는지(엔진이 정함) */
  cancellable?: boolean;
  message: string;
  failed: boolean;
  cancelled: boolean;
  detail: string | null;
  url: string | null;
  need_code: boolean;
  code_wrong: boolean;
  started: number;
  /** 문구가 나온 일. 화면은 지금 준비 상태와 맞을 때만 문구를 보인다 */
  job: "install" | "login" | "";
  /** 갱신 순번(늦게 온 이벤트 버리기) */
  seq: number;
};
export const IDLE_SETUP: SetupState = { phase: "idle", step: "", cancellable: false, message: "", failed: false, cancelled: false, detail: null, url: null, need_code: false, code_wrong: false, started: 0, job: "", seq: 0 };
/** 엔진이 받는 로그인 코드인지(install::code_ok 와 같은 기준) */
export const codeOk = (c: string) => { const t = c.trim(); return !!t && t.length <= 2000 && !/[\u0000-\u001f\u007f]/.test(t); };
export type Node = { name: string; rel: string; dir: boolean; depth: number };
export type GitChange = { kind: "added" | "modified" | "deleted" | "renamed" | "untracked"; path: string };
export type Commit = {
  hash: string; short: string; subject: string; author: string; at: number;
  files: number; insertions: number; deletions: number; merge: boolean; pushed: boolean;
};
export type GitSummary = {
  state: "ok" | "no_git" | "not_repo" | "empty" | "unsafe";
  branch: string | null; upstream: string | null; ahead: number; behind: number;
  changed: GitChange[]; commits: Commit[]; web: string | null;
  /** 갈래들(지금 갈래가 맨 앞). only: 지금 갈래에 없는 기록 수(이슈 153) */
  branches: { name: string; current: boolean; only: number }[];
  /** 올리고 받을 원격 이름. 없으면 GitHub 과 이어지지 않은 폴더(이슈 154) */
  remote: string | null;
};
export type Checks = { state: "pass" | "fail" | "pending" | "none"; items: { name: string; bucket: string; link: string | null }[] };
export type Pr = {
  number: number; title: string; state: "OPEN" | "MERGED" | "CLOSED"; draft: boolean;
  author: string; updated_at: string; url: string; head: string; base: string;
  /** 요청 갈래의 맨 끝 기록. 합칠 때 이 기록일 때만 합친다 */
  head_oid: string;
  /** 남의 복사 저장소(포크)에서 온 요청 */
  fork?: boolean;
  /** 요청을 보낸 저장소의 주인 */
  owner?: string;
};
/** 기능마다 미리 있어야 하는 프로그램(이슈 404). node 는 찾은 버전(v22.12.0) */
export type GhUpdate = { now: string; latest: string };
export type Prereq = { node: string | null; node_major: number; chrome: boolean; node_installable: boolean; git_installable: boolean; gh_installable: boolean };
/** GitHub 브라우저 로그인 진행(이슈 404) */
export type GhEvent = { kind: "code"; code: string; url: string } | { kind: "done"; ok: boolean; cancelled: boolean; message: string };
export type Prs = { state: "ok" | "no_gh" | "logged_out" | "no_remote" | "unsafe" | "timeout" | "error"; items: Pr[]; detail: string | null };
/** 진행 상황 칸(이슈 112) */
export type ProgressState = "todo" | "doing" | "done";
export type ProgressItem = { id: string; text: string; state: ProgressState; created: number };
export type ProgressView = { items: ProgressItem[]; suggestions: string[] };
export type Issue = { number: number; title: string; url: string; labels: string[]; updated_at: string };
export type Issues = { state: Prs["state"]; items: Issue[]; detail: string | null };
export type Changes = { added: string[]; modified: string[]; removed: string[] };
/** 바뀐 내용 전후 비교(이슈 206, Rust snapshot::FileDiff). 줄 번호는 1부터 */
export type DiffLine = { op: "same" | "del" | "add"; old: number | null; new: number | null; text: string };
export type FileDiff =
  | { kind: "text"; hunks: DiffLine[][]; cut: boolean; same: boolean; office: boolean }
  | { kind: "image"; before: string | null; after: string | null }
  | { kind: "other"; reason: string };
/** 허락한 컴퓨터 앱 하나(이슈 296): 보이는 이름과 번들 ID. 조작은 번들 ID 로만 찾는다.
 *  read_ask: 창 읽기도 계획을 확인받은 뒤에만(이슈 298). 끈 값은 적지 않는다(엔진 저장 꼴과 같게) */
export type DesktopApp = { name: string; bundle: string; read_ask?: true };

export type Prefs = {
  /** 사용량을 15분마다 저절로 새로 받기(기본 켬) */
  usage_auto?: boolean;
  /** 창을 닫을 때: 일하는 중일 때만 남기(기본)·늘 남기·바로 끝내기(#155) */
  close_mode?: "auto" | "tray" | "quit";
  /** 일하는 동안 잠들지 않기(기본 켬, #155) */
  keep_awake?: boolean;
  theme?: "system" | "light" | "dark";
  /** 화면 언어(이슈 246). 비어 있으면 처음 켤 때 정한다 */
  lang?: "ko" | "en";
  service?: ServiceId;
  model?: string | null;
  /** 서비스마다 고른 계정 id(이슈 252). 없으면 기본 계정 */
  accounts?: Partial<Record<ServiceId, string>>;
  effort?: string;
  /** 답 말투(이슈 133): 보통(기본) · 짧게 · 쉽게 */
  tone?: string;
  tabs?: string[];
  extensions?: boolean;
  /** 질문 단계 웹 검색(#127), 기본 켬 */
  web?: boolean;
  files_open?: boolean;
  /** 왼쪽 목록 폭(px, 이슈 372). 넓은 창에서만 쓴다. 없으면 300 */
  sidebar_width?: number;
  /** 접어 둔 묶음·하위 폴더 키(이슈 383). 다시 켜도 접힌 채로 */
  folded?: string[];
  /** 확인 방식(이슈 149): 꼼꼼히(계획을 확인받음, 기본) · 믿고 맡기기(바로 바꿈) */
  confirm?: "careful" | "trust";
  /** 사용량을 다 쓰면 묻지 않고 넘길 AI(이슈 481). 없으면 물어본다 */
  auto_handoff?: ServiceId | null;
  /** 다 만든 뒤 안전 점검을 맡길 AI(이슈 482). 없으면 만든 AI */
  check_ai?: ServiceId | null;
  /** 일하는 동안 작은 불씨 친구 보이기(기본 켬, 이슈 160) */
  buddy?: boolean;
  /** 어디서나 부르는 단축키 ⌘⇧Space(기본 끔, 이슈 160) */
  quick_key?: boolean;
  /** 웹사이트 대신 조작을 허락한 사이트(https://host, 이슈 148). 비면 끔 */
  browse_sites?: string[];
  /** 대신 조작해도 되는 컴퓨터 앱(이슈 256·296). 글자 항목은 #296 전에 저장한 이름이라 설정 화면이 번들 ID 로 옮긴다 */
  desktop_apps?: (DesktopApp | string)[];
  /** 답이 끝나면 컴퓨터 알림(기본 켬, #122) */
  notify_done?: boolean;
  /** 새 버전을 뒤에서 받아 두고 다시 켤지 묻기(이슈 390). 없으면 켬 */
  auto_update?: boolean;
  /** 데스크톱 앱 세션 보이기(이슈 407, 기본 켬) */
  desktop_sessions?: boolean;
  /** 변경 확인이 필요하면 컴퓨터 알림(기본 켬, #122) */
  notify_ask?: boolean;
  /** 알림 제목에 대화 이름 보이기(기본 켬). 끄면 제목이 Calcifer */
  notify_name?: boolean;
};
/** 기억 하나. folder 가 있으면 그 폴더에서만 쓰는 기억(이슈 137) */
export type Note = { text: string; at: string; by: "ai" | "me"; folder?: string };
export type MemoryView = { on: boolean; items: Note[]; notice: string };
export type Window = { name: string; used: number; resets_at: number | null };
export type Limits = { service: string; at: number; windows: Window[] };
export type UsageView = { today: number; week: number; week_cost: number; limits: Limits[] };
export type Tool = { name: string; description: string; read_only: boolean };
export type Slot = { place: string; key: string; label: string; path: boolean };
/** 도구 쓰기 방식(이슈 146): 그냥 쓰기 · 확인한 뒤에만 · 막기 */
export type ToolMode = "auto" | "ask" | "block";
/** 관리자 정책(이슈 232, Rust policy::Policy) */
export type Policy = {
  services: ServiceId[]; web: boolean | null; extensions: boolean | null; connections: boolean | null;
  message: string; active: boolean; broken: boolean;
};
export type LinkView = {
  name: string; kind: string; summary: string; enabled: boolean; source: string; transport: string;
  tools: Tool[]; read_tools: string[];
  /** 도구마다 쓰기 방식(이슈 146) */
  modes?: Record<string, ToolMode>;
  missing: Slot[]; values: string[]; unusual: boolean; needs_ok: boolean; program: string;
  /** 열쇠 없이 브라우저 로그인으로 쓰는 주소 연결(이슈 234) */
  login?: boolean;
  /** 브라우저 로그인을 마쳤는지(이슈 348) */
  logged?: boolean;
};
export type Outcome = { ok: boolean; tools: Tool[]; problem: string; detail: string };
export type ExtItem = {
  // i18n-ok: 엔진이 보내는 값의 타입(화면에서는 Settings 의 extWord 로 바꿔 보여 줌)
  kind: "스킬" | "에이전트"; name: string; description: string; path: string; scope: "모든 폴더" | "이 폴더";
  on: boolean; problems: string[]; linked: boolean;
};
/** 오른쪽 패널 안 파일 보기(이슈 204, Rust files::Peek) */
export type Peek =
  | { kind: "text"; text: string; html: string | null; cut: boolean }
  | { kind: "table"; rows: string[][]; cut: boolean }
  | { kind: "image"; url: string }
  | { kind: "office"; text: string }
  | { kind: "page" }
  | { kind: "other"; reason: string };
export type Candidate = { rel: string; size: number; secret: boolean; why: "name" | "content" | null };
export type Candidates = { files: Candidate[]; cut: boolean; partial: boolean };
/** 같은 와이파이로 보여 주기 전에 볼 것(이슈 142) */
export type LanPreview = { shown: number; sample: string[]; secret: string[]; app: boolean };
/** 이 폴더 지침(이슈 137) */
export type FolderGuide = { guide: string; keep: string[]; refs: string[]; own_memory: boolean; readonly?: boolean };
export type FolderView = { folder: string; folder_name: string; guide: FolderGuide; preview: string; missing: string[] };
export type Update = { version: string; url: string };
/** 개발 서버(이슈 141): label 은 실행할 명령, script 는 package.json 에 적힌 내용 */
export type SendInput = {
  id: string;
  text: string;
  service: ServiceId;
  model: string | null;
  model_label: string;
  effort: string;
  files: string[];
  guide?: string;
  readonly?: boolean;
  /** 확인을 기다리는 계획을 고쳐 달라는 글(이슈 483): 지금 계획은 그만두고 이 글을 먼저 보낸다 */
  revise?: boolean;
  /** 이 자리의 내 요청부터 새 판으로 다시 보낸다(#129) */
  rewind?: number;
  /** 그 자리에 있어야 할 요청 글. 다르면 엔진이 거절한다(낡은 자리로 엉뚱한 요청을 밀지 않게) */
  rewind_body?: string;
  /** 자세히 조사하기(이슈 128): 읽기만·웹 검색·깊게, 보고서 꼴 */
  research?: boolean;
  /** 글 머리말로 조사 모드를 켜지 않는다(할 일 '시작', 이슈 338) */
  plain?: boolean;
  /** '요약하고 이어가기'(이슈 131): 글은 엔진이 정하고 읽기만 한다 */
  summary?: boolean;
  /** 고른 계정(이슈 252). 빼면 엔진이 화면 설정의 고른 계정을 쓴다 */
  account?: string | null;
};

/** 입력창에서 고른 것: AI·모델·생각할 시간과 이번 요청에만 켜는 것 */
export type SendMeta = { service: ServiceId; model: string | null; label: string; effort: string; research?: boolean; plain?: boolean; /** 이 대화에서만 쓰는 AI 의 계정(이슈 481). 빼면 고른 계정 */ account?: string };
/** 입력창의 글·첨부·고른 것을 엔진에 보낼 모양으로 */
export const toInput = (id: string, text: string, files: string[], m: SendMeta): SendInput => ({
  id, text, files, service: m.service, model: m.model, model_label: m.label, effort: m.effort, research: m.research || undefined, plain: m.plain || undefined, account: m.account,
});

/** 실행 단추(이슈 151) */
export type RunButton = { name: string; command: string; prep: boolean };
export type RunStatus = { command: string; running: boolean; code: number | null; lines: string[] };
export type RunPanel = { buttons: RunButton[]; suggested: RunButton[]; needs_prep: boolean; status: RunStatus };
/** 'run-out' 이벤트: 0.1초마다 모은 새 줄, 끝나면 done */
export type RunOut = { folder: string; lines: string[]; done: boolean };
/** 스킬 모음 한 칸(이슈 147) */
export type ShopShelf = { name: string; title: string; role: string; summary: string; example: string; body: string; installed: boolean };
/** 팀 꾸러미(이슈 143) */
export type PackChoices = { guide: boolean; skills: { name: string; description: string }[]; links: string[] };
export type Pack = {
  guide: { guide: string; keep: string[]; readonly: boolean } | null;
  skills: { name: string; description: string; body: string; files: string[] }[];
  links: string;
  link_names: string[];
};
export type PackApplied = { guide: boolean; skills: string[]; skipped: string[]; links: string[] };
/** 로그인한 계정(메일·요금제). 읽을 수 있는 서비스만(이슈 324) */
export type Who = { name: string | null; plan: string | null };

/** 정해진 시간마다 돌리기(이슈 159) */
export type Repeat = "daily" | "weekdays" | "weekly";
export type ScheduleJob = {
  id: string; chat: string; text: string; repeat: Repeat; hour: number; minute: number; weekday: number;
  on: boolean; created: number; last: number | null; when: string; next: number | null;
};

/** 함께 쓰는 작업 공간(이슈 248) */
export type TeamSaid = { kind: string; title: string; body: string };
export type TeamShared = { id: string; title: string; updated: number; messages: TeamSaid[] };
export type TeamMember = { id: string; name: string; updated: number; sessions: TeamShared[] };
export type TeamView = {
  folder: string;
  on: boolean;
  joined: boolean;
  name: string;
  /** 지금 이 폴더를 바꾸는 다른 사람 */
  busy: string | null;
  others: TeamMember[];
};

/** 메신저 연결 상태(토큰은 오지 않는다, 이슈 247) */
/** 휴대폰에서 보기(이슈 399). 엔진 `approve::View` */
export type RemoteView = {
  on: boolean;
  url: string | null;
  pair: { url: string; left: number; size: number; path: string } | null;
  phones: { id: string; name: string; added: number; seen: number; moved: boolean }[];
};
export type MessengerView = {
  connected: boolean;
  bot: string;
  folder: string | null;
  paired: boolean;
  /** 묶기 전에만: 봇에게 보낼 코드와 남은 초 */
  code: string | null;
  code_left: number;
  /** 마지막으로 받지 못한 까닭(다시 받으면 비움) */
  problem: string | null;
  /** 컴퓨터에서 하던 대화의 끝남·확인 필요도 알릴지(이슈 399) */
  alert: boolean;
};

/** 창 스레드 밖에서 도는 저장은 순서가 바뀔 수 있다. 순서가 뜻을 갖는 것(연 대화·초안·첨부)은 앞 것이 끝난 뒤 보낸다(이슈 421) */
let writes: Promise<void> = Promise.resolve();
const inOrder = (cmd: string, args: Record<string, unknown>) => (writes = writes.then(() => invoke<void>(cmd, args)).catch(() => {}));

/** 입력을 잠시 멈추면 저장할 초안(한 번에 한 대화) */
let soon: { id: string; draft: string; timer: ReturnType<typeof setTimeout> } | null = null;
function flushDraft() {
  if (!soon) return;
  const { id, draft, timer } = soon;
  clearTimeout(timer);
  soon = null;
  void inOrder("save_draft", { id, draft });
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  list: () => invoke<Row[]>("list"),
  /** 진행 알림마다 읽는 가벼운 값: 그 대화의 목록 줄과 진행 상태(이슈 421) */
  liveNow: (id: string) => invoke<{ row: Row | null; live: Live | null }>("live_now", { id }),
  // 컴퓨터 앱 대신 조작(이슈 256)
  desktopInstalled: () => invoke<DesktopApp[]>("desktop_installed"),
  desktopMigrate: () => invoke<[DesktopApp[], string[]]>("desktop_migrate"),
  desktopSupported: () => invoke<boolean>("desktop_supported"),
  // 저장을 기다리는 초안이 있으면 먼저 저장한다. 대화를 빨리 오가도 방금 쓴 글이 보이게
  conversation: (id: string) => {
    flushDraft();
    return writes.then(() => invoke<Conversation>("conversation", { id }));
  },
  setOpen: (id: string | null) => inOrder("set_open", { id }),
  pickFolder: () => invoke<string | null>("pick_folder"),
  checkFolder: (path: string) => invoke<void>("check_folder", { path }),
  makeFolder: (name: string) => invoke<string>("make_folder", { name }),
  create: (folder: string, secret = false) => invoke<string>("create", { folder, secret }),
  /** 말로 입력하기(이슈 134): 맥 받아쓰기를 켠다. 글은 OS 가 지금 입력창에 넣는다 */
  dictate: () => invoke<void>("dictate"),
  rename: (id: string, title: string) => invoke<void>("rename", { id, title }),
  remove: (id: string) => invoke<void>("remove", { id }),
  saveDraft: (id: string, draft: string) => inOrder("save_draft", { id, draft }),
  /** 입력을 0.5초 멈추면 저장한다 */
  draftSoon: (id: string, draft: string) => {
    if (soon?.id === id) clearTimeout(soon.timer);
    else flushDraft();
    soon = { id, draft, timer: setTimeout(flushDraft, 500) };
  },
  /** 저장을 기다리는 초안을 버린다(보냈거나 비웠을 때) */
  dropDraft: (id: string) => {
    if (soon?.id !== id) return;
    clearTimeout(soon.timer);
    soon = null;
  },
  /** "now" 바로 보냄, "queued" 지금 일이 끝나면 보냄(이슈 208) */
  // 보내면 엔진이 초안을 비우므로 앞선 저장이 뒤늦게 되살리지 않게 기다린다
  send: (input: SendInput) => writes.then(() => invoke<"now" | "queued">("send", { input })),
  queueRemove: (id: string, index: number) => invoke<void>("queue_remove", { id, index }),
  queueResume: (id: string) => invoke<void>("queue_resume", { id }),
  /** 맡겨 둔 요청 꺼내 고치기·바로 보내기(이슈 259) */
  queueTake: (id: string, index?: number) => invoke<{ text: string; files: string[] }>("queue_take", { id, index: index ?? null }),
  queueNow: (id: string, index: number) => invoke<void>("queue_now", { id, index }),
  stop: (id: string) => invoke<void>("stop", { id }),
  /** 한도로 멈춘 일을 고른 AI 로 잇는다(이슈 481). index 는 한도 카드 자리. 보낼 글은 엔진이 기록에서 만든다 */
  handoff: (input: { id: string; index: number; service: ServiceId; model: string | null; model_label: string; effort: string; account: string | null }) =>
    invoke<void>("handoff", { input }),
  handoffTargets: (id: string) => invoke<HandoffTargets>("handoff_targets", { id }),
  chatAiClear: (id: string) => invoke<void>("chat_ai_clear", { id }),
  switchVersion: (id: string, index: number, k: number) => invoke<void>("switch_version", { id, index, k }),
  search: (query: string) => invoke<Hit[]>("search", { query }),
  /** delete: 계획에 적힌 지울 파일까지 허락하는지(이슈 140) */
  confirm: (id: string, yes: boolean, del = false, run = false, tools = false) => invoke<boolean>("confirm", { id, yes, delete: del, run, tools }),
  revertPreview: (id: string) => invoke<Changes>("revert_preview", { id }),
  revert: (id: string, only: string[] | null) => invoke<string>("revert", { id, only }),
  changeDiff: (id: string, path: string) => invoke<FileDiff>("change_diff", { id, path }),
  revertToPreview: (id: string, msg: number) => invoke<{ changes: Changes; undo: number }>("revert_to_preview", { id, msg }),
  revertTo: (id: string, msg: number) => invoke<string>("revert_to", { id, msg }),
  readiness: (service: ServiceId, account: string | null = null) => invoke<Readiness>("readiness", { service, account }),
  whoami: (service: ServiceId, account: string | null = null) => invoke<Who | null>("whoami", { service, account }),
  setupState: (service: ServiceId, account: string | null = null) => invoke<SetupState>("setup_state", { service, account }),
  installService: (service: ServiceId) => invoke<void>("install_service", { service }),
  installCancel: (service: ServiceId) => invoke<void>("install_cancel", { service }),
  loginStart: (service: ServiceId, account: string | null = null) => invoke<void>("login_start", { service, account }),
  loginCode: (service: ServiceId, code: string, account: string | null = null) => invoke<void>("login_code", { service, code, account }),
  loginCancel: (service: ServiceId, account: string | null = null) => invoke<void>("login_cancel", { service, account }),
  /** 미리 있어야 하는 프로그램 준비(이슈 404) */
  prereqStatus: () => invoke<Prereq>("prereq_status"),
  gitInstallStart: () => invoke<void>("git_install_start"),
  nodeInstall: () => invoke<string>("node_install"),
  nodeInstallCancel: () => invoke<void>("node_install_cancel"),
  ghInstall: () => invoke<string | null>("gh_install"),
  /** 앱이 받아 둔 gh 의 새 버전(이슈 417). 앱이 두지 않은 gh 거나 가장 새 버전이면 null */
  ghUpdateCheck: () => invoke<GhUpdate | null>("gh_update_check"),
  ghUpdate: () => invoke<string | null>("gh_update"),
  ghInstallable: () => invoke<boolean>("gh_installable"),
  ghInstallCancel: () => invoke<void>("gh_install_cancel"),
  installsRunning: () => invoke<{ gh: boolean; node: boolean }>("installs_running"),
  ghLoginState: () => invoke<GhEvent | null>("gh_login_state"),
  ghLoginStart: () => invoke<GhEvent | null>("gh_login_start"),
  ghLoginCancel: () => invoke<void>("gh_login_cancel"),
  models: (service: ServiceId, account: string | null = null) => invoke<Choice[]>("models", { service, account }),
  /** 계정 여러 개(이슈 252) */
  accountsGet: () => invoke<Account[]>("accounts_get"),
  accountAdd: (service: ServiceId, name: string) => invoke<Account>("account_add", { service, name }),
  accountRename: (id: string, name: string) => invoke<void>("account_rename", { id, name }),
  /** 로그아웃까지 끝냈으면 true. false 면 지우기는 했지만 로그인 정보 일부가 남았을 수 있다 */
  accountRemove: (id: string) => invoke<boolean>("account_remove", { id }),
  services: () => invoke<ServiceInfo[]>("services"),
  efforts: () => invoke<string[]>("efforts"),
  prefs: () => invoke<Prefs>("prefs"),
  setPref: (key: keyof Prefs, value: unknown) => invoke<void>("set_pref", { key, value }),
  tree: (id: string) => invoke<Node[]>("tree", { id }),
  gitSummary: (id: string) => invoke<GitSummary>("git_summary", { id }),
  gitCommitFiles: (id: string, hash: string) => invoke<GitChange[]>("git_commit_files", { id, hash }),
  gitPrs: (id: string) => invoke<Prs>("git_prs", { id }),
  /** 진행 상황 칸(이슈 112): 폴더별 할 일과 마지막 답의 제안, GitHub 열린 이슈(읽기만) */
  progressGet: (id: string) => invoke<ProgressView>("progress_get", { id }),
  progressAdd: (id: string, text: string) => invoke<ProgressView>("progress_add", { id, text }),
  progressMove: (id: string, item: string, state: ProgressState) => invoke<ProgressView>("progress_move", { id, item, state }),
  progressRemove: (id: string, item: string) => invoke<ProgressView>("progress_remove", { id, item }),
  progressClearDone: (id: string) => invoke<ProgressView>("progress_clear_done", { id }),
  gitIssues: (id: string) => invoke<Issues>("git_issues", { id }),
  // 저장 기록 쓰기(이슈 153). 돌려주는 글은 끝난 뒤 알림으로 보인다
  gitStart: (id: string) => invoke<string>("git_start", { id }),
  gitRecord: (id: string, message: string) => invoke<string>("git_record", { id, message }),
  gitRestorePreview: (id: string, hash: string) => invoke<GitChange[]>("git_restore_preview", { id, hash }),
  gitRestore: (id: string, hash: string) => invoke<string>("git_restore", { id, hash }),
  gitBranch: (id: string, kind: "new" | "switch" | "merge" | "drop", name: string) =>
    invoke<string>("git_branch", { id, kind, name }),
  // 올리기·받기·검토 요청(이슈 154)
  gitSync: (id: string, kind: "fetch" | "push" | "pull") => invoke<string>("git_sync", { id, kind }),
  gitPrCreate: (id: string, title: string, body: string) => invoke<string>("git_pr_create", { id, title, body }),
  gitPrChecks: (id: string, number: number) => invoke<Checks>("git_pr_checks", { id, number }),
  gitPrMerge: (id: string, number: number, head: string) => invoke<string>("git_pr_merge", { id, number, head }),
  image: (id: string, path: string) => invoke<string | null>("image", { id, path }),
  openFile: (id: string, path: string, sure = false) => invoke<void>("open_file", { id, path, sure }),
  filePeek: (id: string, path: string) => invoke<Peek>("file_peek", { id, path }),
  /** 미리보기 창을 연다. 실행해서 보는 웹앱 폴더면 알림 글을 돌려준다 */
  pagePreview: (id: string, path: string) => invoke<string | null>("page_preview", { id, path }),
  reveal: (id: string, path: string | null = null) => invoke<void>("reveal", { id, path }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  /** 대화 내보내기(이슈 143): md·html·pdf. 저장한 경로, 그만두면 null */
  exportChat: (id: string, format: "md" | "html" | "pdf" = "md") => invoke<string | null>("export", { id, format }),
  /** 팀 꾸러미(이슈 143) */
  packChoices: (id: string | null) => invoke<PackChoices>("pack_choices", { id }),
  packMake: (input: { id: string | null; guide: boolean; skills: string[]; links: string[] }) => invoke<string | null>("pack_make", { input }),
  packOpen: () => invoke<Pack | null>("pack_open"),
  packApply: (input: { id: string | null; guide: boolean; skills: string[]; links: boolean }) => invoke<PackApplied>("pack_apply", { input }),
  /** 예전 키 넣기를 치우며 넣어 둔 키를 지웠는지(한 번만 true, 이슈 324) */
  keysRetired: () => invoke<boolean>("keys_retired"),
  /** 정해진 시간마다 돌리기(이슈 159) */
  scheduleList: (id: string) => invoke<ScheduleJob[]>("schedule_list", { id }),
  scheduleSave: (input: { id: string; chat: string; text: string; repeat: Repeat; hour: number; minute: number; weekday: number; on: boolean }) =>
    invoke<ScheduleJob[]>("schedule_save", { input }),
  /** calcifer:// 링크로 켜졌을 때 열 대화(이슈 160), 없으면 null */
  linkPending: () => invoke<string | null>("link_pending"),
  /** 따로 된 작업 공간(이슈 144) */
  workspaceStart: (input: { id: string; count: number; text: string; service: ServiceId; model: string | null; model_label: string; effort: string }) =>
    invoke<string[]>("workspace_start", { input }),
  workspacePlan: (id: string) => invoke<SpacePlan>("workspace_plan", { id }),
  workspaceApply: (id: string, mine: string[]) => invoke<SpaceApplied>("workspace_apply", { id, mine }),
  workspaceDiscard: (id: string) => invoke<null>("workspace_discard", { id }),
  /** 쓰던 도구의 대화 가져오기(이슈 160) */
  importList: (id: string) => invoke<ImportFound[]>("import_list", { id }),
  importChat: (id: string, tool: ServiceId, key: string) => invoke<string>("import_chat", { id, tool, key }),
  desktopSync: () => invoke<boolean>("desktop_sync"),
  /** 대화 하나에서 여러 폴더(이슈 178) */
  foldersGet: (id: string) => invoke<Linked[]>("folders_get", { id }),
  foldersAdd: (id: string, path: string) => invoke<Linked[]>("folders_add", { id, path }),
  foldersRemove: (id: string, path: string) => invoke<Linked[]>("folders_remove", { id, path }),
  routeSend: (input: { id: string; at: number; parts: { folder: string; task: string }[]; service: ServiceId; model: string | null; model_label: string; effort: string }) =>
    invoke<string[]>("route_send", { input }),
  routeList: (id: string) => invoke<Record<string, RouteJob[]>>("route_list", { id }),
  /** 폰 화면 보기(이슈 152) */
  phoneList: () => invoke<PhoneDevice[]>("phone_list"),
  phoneShot: (kind: string, id: string) => invoke<string>("phone_shot", { kind, id }),
  /** 큰 일을 나눠 맡기기(이슈 145) */
  workspaceSplit: (input: { id: string; at: number; parts: { title: string; task: string }[]; service: ServiceId; model: string | null; model_label: string; effort: string }) =>
    invoke<string[]>("workspace_split", { input }),
  splitList: (id: string) => invoke<Record<string, SplitJob[]>>("split_list", { id }),
  scheduleRemove: (id: string, chat: string) => invoke<ScheduleJob[]>("schedule_remove", { id, chat }),
  pickFiles: () => invoke<string[]>("pick_files"),
  setAttaching: (id: string, files: string[]) => inOrder("set_attaching", { id, files }),
  memory: () => invoke<MemoryView>("memory_get"),
  memoryAdd: (text: string) => invoke<void>("memory_add", { text }),
  memoryEdit: (index: number, text: string) => invoke<void>("memory_edit", { index, text }),
  memoryRemove: (index: number) => invoke<void>("memory_remove", { index }),
  memoryClear: () => invoke<void>("memory_clear"),
  memoryTurn: (on: boolean) => invoke<void>("memory_turn", { on }),
  usage: () => invoke<UsageView>("usage_get"),
  notifyTest: () => invoke<void>("notify_test"),
  usageRefresh: (service: ServiceId, account: string | null = null) => invoke<Limits[]>("usage_refresh", { service, account }),
  links: () => invoke<LinkView[]>("links_get"),
  linkAdd: (text: string) => invoke<string[]>("link_add", { text }),
  /** 도구 연결 도우미 대화를 만든다(이슈 348). 돌려주는 것은 그 대화 id */
  /** 돌려주는 값은 [대화 id, 새로 만들었는지]. 그 연결의 도우미 대화가 있으면 그 대화다 */
  linkHelperStart: (name: string, title: string, facts: string) => invoke<[string, boolean]>("link_helper_start", { name, title, facts }),
  /** 연결 칸(이슈 348): 넣은 값으로 먼저 확인하고 통과했을 때만 저장한다. address 는 화면이 본 연결 주소 */
  linkFillCheck: (name: string, address: string, fills: [string, string, string][]) => invoke<Outcome>("link_fill_check", { name, address, fills }),
  linkImport: () => invoke<string[]>("link_import"),
  linkRemove: (name: string) => invoke<void>("link_remove", { name }),
  linkEnable: (name: string, on: boolean) => invoke<void>("link_enable", { name, on }),
  linkMode: (name: string, tool: string, mode: ToolMode) => invoke<void>("link_mode", { name, tool, mode }),
  linkFill: (name: string, place: string, key: string, value: string) =>
    invoke<void>("link_fill", { name, place, key, value }),
  linkProbe: (name: string, sure = false) => invoke<Outcome>("link_probe", { name, sure }),
  /** 브라우저 로그인(이슈 234): AI 도구가 로그인 창을 열고, 끝나면 돌아온다 */
  linkLogin: (name: string, service: ServiceId) => invoke<void>("link_login", { name, service }),
  linkLoginCancel: () => invoke<void>("link_login_cancel"),
  /** 관리자 정책(이슈 232) */
  policy: () => invoke<Policy>("policy_get"),
  extList: (folder: string | null) => invoke<{ items: ExtItem[]; unread: string[] }>("ext_list", { folder }),
  extToggle: (folder: string | null, path: string) => invoke<void>("ext_toggle", { folder, path }),
  extTrash: (folder: string | null, path: string) => invoke<void>("ext_trash", { folder, path }),
  extCheckup: (folder: string | null) => invoke<string>("ext_checkup", { folder }),
  extAdvise: () => invoke<string>("ext_advise"),
  shareList: (id: string) => invoke<Candidates>("share_list", { id }),
  /** 실행 칸(이슈 151): 저장한 단추·제안·준비 필요·지금 도는 명령 */
  runPanel: (id: string) => invoke<RunPanel>("run_panel", { id }),
  runSave: (id: string, buttons: RunButton[]) => invoke<RunButton[]>("run_save", { id, buttons }),
  /** 돌리기 시작. 돌려주는 것은 폴더 경로('run-out' 이벤트의 folder 와 같음) */
  runStart: (id: string, command: string) => invoke<string>("run_start", { id, command }),
  runStop: (id: string) => invoke<void>("run_stop", { id }),
  /** 스킬 모음(이슈 147) */
  shopList: () => invoke<ShopShelf[]>("shop_list"),
  /** 더한 것·이미 있어 건너뛴 것(화면 이름) */
  shopInstall: (names: string[]) => invoke<[string[], string[]]>("shop_install", { names }),
  folderGuide: (id: string) => invoke<FolderView>("folder_guide_get", { id }),
  setFolderGuide: (id: string, guide: FolderGuide) => invoke<FolderView>("folder_guide_set", { id, guide }),
  folderGuidePreview: (id: string, guide: FolderGuide) => invoke<string>("folder_guide_preview", { id, guide }),
  shareZip: (id: string, rels: string[]) => invoke<string | null>("share_zip", { id, rels }),
  /** 같은 와이파이로 보여 주기(이슈 142) */
  lanPreview: (id: string) => invoke<LanPreview>("lan_preview", { id }),
  lanGet: (id: string) => invoke<{ url: string } | null>("lan_get", { id }),
  lanStart: (id: string) => invoke<{ url: string }>("lan_start", { id }),
  lanStop: (id: string) => invoke<void>("lan_stop", { id }),
  /** 클라우드로 넘기기(이슈 157) */
  cloudState: (id: string) => invoke<CloudState>("cloud_state", { id }),
  cloudSend: (id: string, task: string) => invoke<Handoff>("cloud_send", { id, task }),
  cloudBranches: (id: string) => invoke<CloudBranch[]>("cloud_branches", { id }),
  cloudTake: (id: string, name: string) => invoke<string>("cloud_take", { id, name }),
  /** 휴대폰에서 보기(이슈 156·399) */
  remoteGet: () => invoke<RemoteView>("remote_get"),
  remoteStart: () => invoke<RemoteView>("remote_start"),
  remoteStop: () => invoke<RemoteView>("remote_stop"),
  /** QR 띄우기(true)·거두기(false) */
  remoteCode: (on: boolean) => invoke<RemoteView>("remote_code", { on }),
  remoteForget: (id: string) => invoke<RemoteView>("remote_forget", { id }),
  /** 함께 쓰는 작업 공간(이슈 248) */
  teamGet: (id: string) => invoke<TeamView>("team_get", { id }),
  teamJoin: (id: string, name: string) => invoke<TeamView>("team_join", { id, name }),
  teamLeave: (id: string) => invoke<TeamView>("team_leave", { id }),
  /** 메신저로 일 맡기기(이슈 247) */
  messengerGet: () => invoke<MessengerView>("messenger_get"),
  messengerConnect: (token: string) => invoke<MessengerView>("messenger_connect", { token }),
  messengerAlert: (on: boolean) => invoke<MessengerView>("messenger_alert", { on }),
  messengerCode: () => invoke<MessengerView>("messenger_code"),
  messengerFolder: (folder: string) => invoke<MessengerView>("messenger_folder", { folder }),
  messengerDisconnect: () => invoke<void>("messenger_disconnect"),
  /** 새 버전 확인. force 면 하루 한 번 기다리지 않고 바로 읽는다('지금 확인' 단추) */
  updateCheck: (force = false) => invoke<Update | null>("update_check", { force }),
  /** 앱 안 업데이트(이슈 251): 서명 공개 키가 있는 판에서만 true */
  updateCanInstall: () => invoke<boolean>("update_can_install"),
  /** 받아 서명을 확인하고 설치한 뒤 다시 켠다(끝나면 돌아오지 않음). 받는 동안 update-progress 이벤트 */
  /** expected: 화면이 보여 준 새 버전. 받아 둔 것과 다르면 엔진이 버리고 새로 받는다(이슈 390 코드 리뷰) */
  updateInstall: (expected?: string) => invoke<void>("update_install", { expected: expected ?? null }),
  /** 새 버전을 뒤에서 받아 서명을 확인해 둔다(이슈 390). 받아 둔 버전, 없으면 null. 진행 알림은 없다 */
  updatePrepare: () => invoke<string | null>("update_prepare"),
  /** 받아 둔 버전(받지 않음) */
  updateReadyVersion: () => invoke<string | null>("update_ready_version"),
  /** 받아 둔 새 버전 버리기('새 버전 미리 받아 두기'를 끌 때) */
  updateDiscard: () => invoke<void>("update_discard"),
};

/** 오류를 화면에 보일 글로 */
export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  // 엔진이 글과 표시를 함께 보낸 오류(git 받기·합치기의 GitErr)
  if (e && typeof e === "object" && typeof (e as { message?: unknown }).message === "string") return (e as { message: string }).message;
  return t("알 수 없는 오류가 났어요.");
}
