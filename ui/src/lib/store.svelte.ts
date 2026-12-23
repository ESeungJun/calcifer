// 화면 전체 상태: 왼쪽 목록, 위쪽 탭, 고른 탭, 화면 설정. 대화 내용은 Chat 이 따로 읽는다.
import { SvelteSet } from "svelte/reactivity";
import { listen } from "@tauri-apps/api/event";
import { isLang, setLang, systemLang, t, tk } from "../i18n/index.svelte";
import { REPO_PAGE } from "./report";
import { api, errText, hasLimits, limitKey, multiAccount, setupKey, toInput, type Account, type Limits, type Live, type Policy, type Prefs, type Row, type Prs, type SendMeta, type ServiceId, type ServiceInfo, type SetupState } from "../app";

export const SETTINGS = "settings";
export const START = "start";
/** 새 대화 화면에서 보낸 첫 요청(이슈 483) */
export type First = { text: string; files: string[]; meta: SendMeta };
/** ＋ 메뉴 폭(이슈 432). 화면 끝에서 넘치지 않게 자리를 잡을 때도 쓴다 */
export const NEW_MENU_W = 248;

/** 설정 메뉴(왼쪽 패널이 이 목록으로 바뀐다). 이름은 그릴 때 t 로 바꾼다 */
export const SETTINGS_PAGES = [
  ["general", tk("일반")],
  ["screen", tk("화면")],
  ["usage", tk("사용량")],
  ["memory", tk("기억")],
  ["links", tk("도구 연결")],
  ["extensions", tk("스킬·에이전트")],
  // 일반에 몰린 강한 기능을 성격별로 나눔(이슈 402)
  ["control", tk("웹·앱 쓰기")],
  ["remote", tk("모바일 연동")],
  ["about", tk("정보")],
] as const;

/** 이 시간(초)보다 오래된 사용량 값은 저절로 새로 받는다 */
const USAGE_STALE = 15 * 60;
/** 로그인 전 서비스·계정은 이만큼(초) 사용량 자동 확인을 쉰다(이슈 252 코드 리뷰) */
const NOT_READY_WAIT = 10 * 60;

/** 오른쪽 패널의 글 칸에 적던 것: 기록 설명, 새 시도 이름, 검토 요청, 할 일, 명령 */
export type PanelDraft = { message: string; naming: boolean; tryName: string; making: boolean; /** 어느 브랜치의 요청을 적던 것인지. 브랜치를 옮기면 옛 제목이 따라가지 않게 */ from: string; title: string; body: string; todo: string; command: string };
type RunEvent = { id: string; kind: "live" | "messages" | "list" | "usage" };

/** 대화가 속한 폴더: 딸린 대화(사본 폴더에서 일함)는 원래 폴더로 본다(이슈 327). 목록 묶음과 탭 줄이 같이 쓴다 */
export const homeOf = (r: Row | undefined): string | undefined => (r ? (r.origin ?? r.folder) : undefined);

/** 확인 창 형식(이슈 431): normal · danger(되돌릴 수 없는 확인) */
export type AskMode = "normal" | "danger";
type Asking = { text: string; yes: string; no: string; mode: AskMode; still?: () => boolean; resolve: (v: boolean) => void };

class Ui {
  rows = $state<Row[]>([]);
  /** 첫 목록을 받았는지. 받기 전 빈 목록을 '처음 쓰는 사람'으로 보지 않게(이슈 172) */
  loaded = $state(false);
  tabs = $state<string[]>([]);
  active = $state<string | null>(null);
  /** 어디서나 부르는 단축키를 누를 때마다 올라간다(이슈 160): 입력창이 이것을 보고 커서를 가져간다 */
  quickTick = $state(0);
  prefs = $state<Prefs>({});
  version = $state("");
  services = $state<ServiceInfo[]>([]);
  /** 관리자 정책(이슈 232). 없으면 null */
  policy = $state<Policy | null>(null);
  // i18n-ok: 엔진에 그대로 넘기는 값(화면에 보일 때 t 로 감쌈)
  efforts = $state<string[]>(["자동", "빠르게", "균형", "깊게"]);
  toast = $state<{ text: string; error: boolean } | null>(null);
  /** 읽기를 시작한 차례. 늦게 온 응답이 나중에 시작한 읽기의 값을 덮지 않게 견준다(이슈 421) */
  private seq = 0;
  private listAt = 0;
  private rowAt = new Map<string, number>();
  /** 지우는 중인 대화 */
  private removing = new Set<string>();
  /** 진행 상태를 읽는 중인 대화. 값이 참이면 그사이 알림이 또 와서 끝난 뒤 한 번 더 읽는다 */
  private reading = new Map<string, boolean>();
  /** 대화마다 마지막으로 읽은 진행 상태와 그 차례 */
  lives = $state<Record<string, { at: number; live: Live | null }>>({});
  /** 대화마다 온 알림 수(진행 중 활동 포함). 가벼운 읽기(파일 칸)에 쓴다 */
  ticks = $state<Record<string, number>>({});
  /** 검색에서 눌러 연 대화의 그 자리(대화 화면이 그 요청으로 스크롤하고 지운다, #120 P1-7) */
  focus = $state<{ id: string; index: number } | null>(null);
  /** 대화 내용이 바뀐 때(차례가 끝나거나 확인을 받은 때)만 오르는 수. 진행 중 활동마다 오르는 ticks 와 달리 무거운 읽기(저장 기록)에 쓴다 */
  msgTicks = $state<Record<string, number>>({});
  /** 검토 요청을 받아 둔 것(대화별, 받은 시각). 패널이 대화마다 새로 만들어져도 1분 안에는 다시 받지 않는다 */
  prsCache: Record<string, { at: number; prs: Prs }> = {};
  /** 시작 화면에서 고른 폴더로 대화를 만들 때 쓸 '새 대화' 탭 */
  startFolder = $state<string | null>(null);
  /** 시작 화면의 '기록 남기지 않기'(이슈 136). ＋ 메뉴의 '기록 남기지 않는 대화'가 켠 채로 연다(이슈 432) */
  startSecret = $state(false);
  /** 첫 요청과 함께 새 대화를 만드는 중(이슈 483) */
  private creating = false;
  /** 새 대화 화면에 쓰던 글·첨부(이슈 483). 아직 대화가 없어 앱이 켜진 동안만 둔다 */
  startText = $state("");
  startFiles = $state<string[]>([]);
  /** 새 대화 화면의 입력창을 새로 그리게 한다(보이는 채로 비울 때) */
  startKey = $state(0);
  /** 열린 ＋ 메뉴의 자리와 연 단추(이슈 432). 닫히면 null */
  newMenu = $state<{ top: number; left: number; from: HTMLElement } | null>(null);
  /** 설정 페이지에서 고른 칸 */
  settingsPage = $state("general");
  /** 새 버전(있으면) */
  update = $state<{ version: string; url: string } | null>(null);
  /** 앱 안 업데이트를 쓸 수 있는 판인지(이슈 251). 아니면 릴리스 페이지를 연다 */
  canInstall = $state(false);
  /** 뒤에서 받아 서명까지 확인해 둔 새 버전(이슈 390). 누르면 받지 않고 바로 바꾼다 */
  updateReady = $state<string | null>(null);
  /** 설정을 읽었는지. 못 읽었으면 끈 사람일 수 있어 미리 받지 않는다(보안 리뷰) */
  prefsOk = false;
  /** 이번 실행에서 다시 켤지 이미 물어본 버전. 같은 버전은 한 번만 묻는다 */
  private asked: string | null = null;
  /** 받는 중이면 받은 비율(0~100, 전체 크기를 모르면 -1). 아니면 null */
  installing = $state<number | null>(null);
  /** 결과 공유 창을 띄운 대화(목록 ⋯ 메뉴, 변경 요약 카드에서 연다) */
  sharing = $state<string | null>(null);
  /** 같은 와이파이로 보여 주기 창을 연 대화(이슈 142) */
  lanning = $state<string | null>(null);
  /** 클라우드로 넘기기 창을 연 대화(이슈 157) */
  clouding = $state<string | null>(null);
  /** 대화별 켜 둔 와이파이 링크(앱을 끄면 서버도 꺼지므로 메모리에만) */
  lanLinks = $state<Record<string, string>>({});
  /** 팀 꾸러미 창(이슈 143). id 는 지침을 담거나 더할 대화, 없으면 null */
  packing = $state<{ id: string | null } | null>(null);
  /** 함께 쓰기 창(이슈 248): 그 대화의 폴더 */
  teaming = $state<string | null>(null);
  /** 정해진 시간마다 돌리기 창(이슈 159): 대화와 처음 넣어 둘 요청 글 */
  scheduling = $state<{ id: string; text?: string } | null>(null);
  /** 여러 안 받기 창(이슈 144): 대화, 보낼 글, 고른 AI */
  branching = $state<{ id: string; text: string; meta: { service: ServiceId; model: string | null; label: string; effort: string } } | null>(null);
  /** 작업 공간의 바뀐 것을 원래 폴더에 넣는 창(이슈 144) */
  merging = $state<{ id: string } | null>(null);
  /** 쓰던 도구의 대화 가져오기 창(이슈 160) */
  importing = $state<{ id: string } | null>(null);
  /** 폴더 지침 창을 연 대화(이슈 137) */
  guiding = $state<string | null>(null);
  /** 좁은 창(1100px 미만)에서 덮어 연 오른쪽 패널. 넓은 창의 열림은 prefs.files_open 에 남긴다 */
  panelNarrow = $state(false);
  /** 넓은 창에서 옆에 붙은 패널이 있는지. 창 배치가 그만큼 자리를 비운다(이슈 483) */
  panelDocked = $state(false);
  /** 오른쪽 패널에 열어 달라는 칸(이슈 431: 변경이 끝나면 '이번 변경'으로). 패널이 받아 열고 비운다 */
  panelWant = $state<{ id: string; view: "changes" | "history" | "reviews" } | null>(null);

  /** 변경이 끝나 저절로 연 대화(이슈 431). 설정(files_open)에는 남기지 않는다 */
  panelAuto = new SvelteSet<string>();
  /** 저절로 열린 패널을 직접 닫은 대화: 다시 저절로 열지 않는다 */
  private panelClosed = new Set<string>();

  /** 새 변경이 끝났을 때 '이번 변경' 칸을 연다. 좁은 창에서는 결과 글을 덮으므로 새로 열지 않는다 */
  openChanges(width: number, id: string) {
    if (!this.panelShown(width, id)) {
      if (width < 1100 || this.panelClosed.has(id)) return;
      this.panelAuto.add(id);
    }
    this.panelWant = { id, view: "changes" };
  }

  /** 그 대화를 열고 오른쪽 패널에 저장 기록을 보인다(클라우드로 넘기기 전 준비, 이슈 483) */
  openRecord(width: number, id: string) {
    this.open(id);
    // 이 대화에서만 연다. 늘 열어 두는 설정(files_open)은 바꾸지 않는다
    if (width < 1100) this.panelNarrow = true;
    else if (!this.panelShown(width, id)) this.panelAuto.add(id);
    this.panelWant = { id, view: "history" };
  }

  /** 오른쪽 패널에 적던 글(이슈 483). 접거나 칸·대화를 바꿔도 남고, 메모리에만 둔다 */
  private drafts = new Map<string, PanelDraft>();
  draftOf(id: string): PanelDraft {
    const kept = this.drafts.get(id);
    if (kept) return kept;
    const made: PanelDraft = $state({ message: "", naming: false, tryName: "", making: false, from: "", title: "", body: "", todo: "", command: "" });
    this.drafts.set(id, made);
    return made;
  }

  share(id: string) {
    this.sharing = id;
  }

  /** 오른쪽 패널이 보이는지(창 너비에 따라 다른 값을 본다) */
  panelShown(width: number, id: string | null = this.active): boolean {
    // 평소에는 닫아 두고 변경이 끝나면 '이번 변경'으로 연다(이슈 431 시안 2.1). 직접 열어 둔 사람은 그 값을 따른다
    return width >= 1100 ? (this.prefs.files_open ?? false) || (!!id && this.panelAuto.has(id)) : this.panelNarrow;
  }

  setPanel(width: number, open: boolean, id: string | null = this.active) {
    if (width < 1100) {
      this.panelNarrow = open;
      return;
    }
    if (!open && id && this.panelAuto.delete(id)) {
      this.panelClosed.add(id);
      if (!this.prefs.files_open) return;
    }
    this.setPref("files_open", open);
  }
  /** 창 안 확인 상자(웹뷰 confirm 대신) */
  asking = $state<Asking | null>(null);
  /** 떠 있는 확인 창이 끝난 뒤 이어서 보일 물음(이슈 397) */
  private askQueue: Asking[] = [];
  /** 오른쪽 패널 등에서 그 대화 입력창에 넣어 달라는 글(보내지는 않음, 이슈 154 'AI 에게 맡기기') */
  filling = $state<{ id: string; text: string } | null>(null);

  /** 그 대화 입력창에 글을 넣는다. 사용자가 읽고 보낸다 */
  fillComposer(id: string, text: string) {
    this.filling = { id, text };
  }
  /** 할 일 '시작'(이슈 328): 그 대화에 바로 보낼 할 일. 그 대화 화면이 받아 보내고 비운다 */
  starting = $state<{ id: string; item: string; text: string; done: (sent: boolean) => void } | null>(null);
  /** '시작'으로 맡긴 할 일(대화 id → 할 일 id). ran: 그 대화가 일하기 시작한 것을 봤는지. 일이 끝나면 진행 상황 칸이 끝남 표시를 권한다 */
  started = $state<Record<string, { item: string; ran: boolean }>>({});

  startTodo(id: string, item: string, text: string): Promise<boolean> {
    return new Promise((done) => (this.starting = { id, item, text, done }));
  }
  /** 마지막으로 본 대화(설정에서 점검 결과를 받을 곳) */
  lastChat = $state<string | null>(null);
  /** 미리보기 창에서 고른 곳(이슈 141). 그 대화의 입력칸이 받아 넣고 비운다 */
  picked = $state<{ id: string; text: string } | null>(null);
  /** 서비스별 요금제 한도(왼쪽 아래 사용량 줄·설정 › 사용량이 함께 쓴다) */
  limits = $state<Limits[]>([]);
  /** 설치·로그인 진행(이슈 124). 자리는 setupKey(서비스, 계정). 화면 부품이 다시 생겨도 이어 보이게 여기에 둔다 */
  setup = $state<Record<string, SetupState>>({});
  /** 더한 계정(이슈 252). 기본 계정은 여기 없다 */
  accounts = $state<Account[]>([]);
  /** 초기화까지 남은 시간을 줄이려고 30초마다 바뀌는 지금 시각(초) */
  now = $state(Math.floor(Date.now() / 1000));
  refreshingUsage = $state<string | null>(null);
  /** 자동 확인이 도는 중(기다리는 사이 다음 틱이 겹치지 않게)과, 로그인 전이라 쉬는 한도 키의 다시 볼 시각. 화면에 안 보이는 값이라 반응형이 아니다 */
  private autoUsing = false;
  private notReadyUntil = new Map<string, number>();
  ready = false;

  row(id: string): Row | undefined {
    return this.rows.find((r) => r.id === id);
  }

  async init() {
    api.appInfo().then((i) => (this.version = i?.version ?? "")).catch(() => {});
    api.services().then((s) => (this.services = s ?? [])).catch(() => {});
    api.policy().then((p) => (this.policy = p?.active ? p : null)).catch(() => {});
    api.efforts().then((e) => e?.length && (this.efforts = e)).catch(() => {});
    let prefsRead = true;
    try {
      this.prefs = (await api.prefs()) ?? {};
    } catch {
      this.prefs = {};
      prefsRead = false;
    }
    this.prefsOk = prefsRead;
    this.applyTheme();
    if (isLang(this.prefs.lang)) setLang(this.prefs.lang);
    // 설정을 못 읽었으면 고른 계정을 정리하지 않는다(저장된 설정을 빈 값으로 덮지 않게)
    void this.loadAccounts(prefsRead);
    // 예전에 넣어 둔 키를 지웠으면 한 번 알린다. 요금이 나가는 곳이 바뀌는 일이라 닫아야 사라지는 확인 상자로(이슈 324)
    api.keysRetired().then(async (gone) => {
      if (!gone) return;
      const see = await this.ask(
        t("API 키로 쓰는 기능을 없앴어요.\n뜻하지 않게 요금이 나가는 일을 막으려고 넣어 둔 키를 지웠어요. 이제 Calcifer 는 키를 넣어 주지 않고 로그인한 계정으로 써요.\n로그인하지 않았다면 설정 › 일반에서 로그인해 주세요. 더 쓰지 않는 키는 발급한 곳에서 지워 주세요."),
        t("계정 보기"), t("닫기"));
      if (see) this.openSettings("general");
    }).catch(() => {});
    // 목록을 못 읽었으면 '처음 쓰는 사람'으로 보지 않는다(사용자 리뷰)
    this.loaded = await this.refresh();
    // 언어를 아직 안 정했으면(이슈 246): 이미 쓰던 사람은 한국어 그대로, 처음 켠 사람은 컴퓨터 언어.
    // 영어 맥을 쓰던 한국 사용자가 업데이트 뒤 갑자기 영어 화면을 보지 않게
    // 설정을 못 읽었으면 저장된 언어를 덮어쓰지 않게 건너뛴다(코드 리뷰)
    if (!isLang(this.prefs.lang) && this.loaded && prefsRead) this.setPref("lang", this.rows.length ? "ko" : systemLang());
    const ids = new Set(this.rows.map((r) => r.id));
    // 설정은 탭이 아니다(이슈 322). 예전 판이 탭으로 저장해 둔 것은 걸러 내고, 맨 앞이었으면 설정 페이지를 연다
    const saved = this.prefs.tabs ?? [];
    this.tabs = saved.filter((t) => ids.has(t));
    if (this.tabs.length) this.select(this.tabs[0]);
    else if (this.rows.length) this.open(this.rows[0].id);
    else this.openStart();
    if (saved.includes(SETTINGS)) {
      this.saveTabs();
      if (saved[0] === SETTINGS) this.openSettings();
    }
    // calcifer:// 링크로 켜졌으면 그 대화를 연다(이슈 160)
    const linked = await api.linkPending().catch(() => null);
    if (linked && ids.has(linked)) this.open(linked);
    try {
      await listen<RunEvent>("run", (e) => this.onEvent(e.payload));
      await listen<{ service: ServiceId; account?: string | null; state: SetupState }>("setup", (e) => this.onSetup(setupKey(e.payload.service, e.payload.account), e.payload.state));
      // 컴퓨터 알림을 보고 돌아오면 그 대화를 연다(#122)
      await listen<string>("open-chat", (e) => {
        if (this.rows.some((r) => r.id === e.payload)) this.open(e.payload);
      });
      await listen<{ id: string; text: string }>("page-pick", (e) => this.onPick(e.payload));
      await listen("quick-input", () => this.quick());
      await listen<{ got: number; total: number | null }>("update-progress", (e) => {
        // 받기가 끝난(실패한) 뒤 늦게 온 알림이 단추를 다시 막지 않게, 받는 중일 때만 반영한다
        if (this.installing === null) return;
        const { got, total } = e.payload;
        this.installing = total ? Math.min(100, Math.floor((got / total) * 100)) : -1;
      });
    } catch {
      // 시험(mockIPC)에서는 이벤트가 없다
    }
    this.ready = true;
    // 데스크톱 앱 세션(이슈 407): 켤 때와 창이 앞에 올 때 맞춘다
    void this.syncDesktop();
    window.addEventListener("focus", () => void this.syncDesktop());
    this.loadLimits();
    setInterval(() => {
      this.now = Math.floor(Date.now() / 1000);
      this.autoUsage();
    }, 30_000);
    setTimeout(() => this.autoUsage(), 5_000);
    void this.checkUpdates();
    // 오래 켜 두어도 새 버전을 알게(엔진은 하루 한 번만 GitHub 을 읽는다)
    setInterval(() => void this.checkUpdates(), 6 * 60 * 60 * 1000);
  }

  private desktopAt = 0;
  /** Claude 데스크톱 앱 세션을 복사본으로 맞춘다(이슈 407). 30초에 한 번까지, force 면 바로 */
  async syncDesktop(force = false) {
    if (!force && Date.now() - this.desktopAt < 30_000) return;
    this.desktopAt = Date.now();
    if (await api.desktopSync().catch(() => false)) await this.refresh();
  }

  onEvent(e: RunEvent) {
    if (e.kind === "usage") return void this.loadLimits();
    if (e.kind === "list") this.refresh();
    if (e.kind === "live") this.readLive(e.id);
    if (e.kind !== "list") this.ticks[e.id] = (this.ticks[e.id] ?? 0) + 1;
    if (e.kind === "messages") this.msgTicks[e.id] = (this.msgTicks[e.id] ?? 0) + 1;
  }

  async loadLimits() {
    try {
      this.limits = (await api.usage())?.limits ?? [];
    } catch {
      // 못 읽으면 지난 값을 그대로 둔다
    }
  }

  /** 계정 목록을 다시 읽고, 지운 계정을 고른 설정은 기본 계정으로 돌린다 */
  async loadAccounts(prune = true) {
    try {
      this.accounts = (await api.accountsGet()) ?? [];
    } catch {
      return;
    }
    if (!prune) return;
    const picked = this.prefs.accounts ?? {};
    const kept = Object.fromEntries(Object.entries(picked).filter(([, id]) => this.accounts.some((a) => a.id === id)));
    if (Object.keys(kept).length !== Object.keys(picked).length) this.setPref("accounts", kept);
  }

  /** 서비스의 더한 계정들 */
  accountsOf(service: ServiceId): Account[] {
    return multiAccount(service) ? this.accounts.filter((a) => a.service === service) : [];
  }

  /** 입력창에서 고른 계정 id. 기본 계정이거나 지운 계정이면 null */
  accountOf(service: ServiceId): string | null {
    const id = this.prefs.accounts?.[service];
    return id && this.accountsOf(service).some((a) => a.id === id) ? id : null;
  }

  pickAccount(service: ServiceId, id: string | null) {
    if ((this.prefs.accounts?.[service] ?? null) === id) return;
    const next = { ...(this.prefs.accounts ?? {}) };
    if (id) next[service] = id;
    else delete next[service];
    this.setPref("accounts", next);
    // 계정마다 쓸 수 있는 모델이 달라(Codex 는 계정 폴더의 목록) 고른 모델은 기본으로 돌린다. 서비스를 바꿀 때와 같다
    if (this.prefs.service === service) this.setPref("model", null);
  }

  /** 한 서비스(더한 계정이면 그 계정)의 한도를 지금 새로 받는다(가장 작은 모델로 짧은 요청 한 번) */
  async refreshUsage(id: ServiceId, quiet = false, account: string | null = null) {
    if (this.refreshingUsage) return;
    this.refreshingUsage = limitKey(id, account);
    try {
      this.limits = (await api.usageRefresh(id, account)) ?? this.limits;
    } catch (e) {
      if (!quiet) this.say(errText(e), true);
    } finally {
      this.refreshingUsage = null;
    }
  }

  /** 켜져 있으면 15분보다 오래된(또는 없는) 값을 저절로 새로 받는다. 일하는 대화가 있으면 그 요청이 값을 주므로 건너뛴다. */
  async autoUsage() {
    if (this.prefs.usage_auto === false || this.refreshingUsage || this.autoUsing) return;
    if (this.rows.some((r) => r.status === "running" || r.status === "waiting")) return;
    this.autoUsing = true;
    try {
      for (const sv of this.services) {
        if (!hasLimits(sv.id)) continue;
        for (const account of [null, ...this.accountsOf(sv.id).map((a) => a.id)]) {
          const key = limitKey(sv.id, account);
          const at = this.limits.find((l) => l.service === key)?.at ?? 0;
          if (this.now - at < USAGE_STALE || (this.notReadyUntil.get(key) ?? 0) > this.now) continue;
          const ready = await api.readiness(sv.id, account).catch(() => "unknown");
          if (ready !== "ready") {
            // 로그인 전 계정은 매 틱마다 로그인 확인 프로그램을 띄우지 않게 한동안 건너뛴다
            this.notReadyUntil.set(key, this.now + NOT_READY_WAIT);
            continue;
          }
          await this.refreshUsage(sv.id, true, account);
          return; // 한 번에 하나씩
        }
      }
    } finally {
      this.autoUsing = false;
    }
  }

  /** 읽기를 시작할 때 받는 차례 번호 */
  stamp() {
    return ++this.seq;
  }

  /** 진행 알림: 그 대화의 진행 상태와 목록 줄만 읽는다. 몰려오면 도는 것 하나와 마지막 하나로 묶는다(이슈 421) */
  private async readLive(id: string) {
    if (this.reading.has(id)) return void this.reading.set(id, true);
    this.reading.set(id, false);
    const at = this.stamp();
    try {
      const now = await api.liveNow(id);
      if (now) {
        this.lives[id] = { at, live: now.live };
        if (now.row && at > this.listAt) this.putRow(now.row, at);
      }
    } catch {
      // 못 읽으면 다음 알림에서 다시 읽는다
    } finally {
      const again = this.reading.get(id);
      this.reading.delete(id);
      if (again) void this.readLive(id);
    }
  }

  private putRow(row: Row, at: number) {
    const i = this.rows.findIndex((r) => r.id === row.id);
    if (i < 0) return void this.refresh();
    this.rows[i] = row;
    this.rowAt.set(row.id, at);
    this.markRan(row);
  }

  private markRan(r: Row) {
    if (r.live && this.started[r.id] && !this.started[r.id].ran) this.started[r.id].ran = true;
  }

  /** 목록을 다시 받는다. 받았으면 true */
  async refresh(): Promise<boolean> {
    const at = this.stamp();
    try {
      const rows = (await api.list()) ?? [];
      if (at < this.listAt) return true; // 나중에 시작한 읽기가 이미 들어왔다
      this.listAt = at;
      // 이 읽기를 시작한 뒤에 따로 읽은 줄은 그대로 둔다
      this.rows = rows.map((r) => ((this.rowAt.get(r.id) ?? 0) > at ? (this.row(r.id) ?? r) : r));
      this.rows.forEach((r) => this.markRan(r));
      // 작업 공간 사본을 지우느라 오래 걸려도, 기록에서 빠진 대화는 바로 닫는다
      for (const id of this.removing) if (!this.row(id)) this.dropTab(id);
      // 막 만든 대화는 목록에 늦게 들어온다. 들어오면 탭 줄의 폴더를 그 대화의 폴더로 맞춘다(이슈 322)
      const now = this.active ? this.row(this.active) : undefined;
      if (now) this.tabFolder = homeOf(now) ?? null;
      return true;
    } catch {
      // 목록을 못 읽으면 지난 목록을 그대로 둔다
      return false;
    }
  }

  applyTheme() {
    const t = this.prefs.theme ?? "system";
    if (t === "system") document.documentElement.removeAttribute("data-theme");
    else document.documentElement.setAttribute("data-theme", t);
  }

  async setPref<K extends keyof Prefs>(key: K, value: Prefs[K]) {
    const before = this.prefs[key];
    this.prefs[key] = value;
    if (key === "theme") this.applyTheme();
    if (key === "lang" && isLang(value)) setLang(value);
    try {
      await api.setPref(key, value ?? null);
    } catch (e) {
      // 저장하지 못했으면(단축키를 걸지 못함 등) 화면도 되돌린다
      this.prefs[key] = before;
      if (key === "theme") this.applyTheme();
      if (key === "lang") setLang(isLang(before) ? before : "ko");
      this.say(errText(e), true);
    }
  }

  saveTabs() {
    const keep = this.tabs.filter((t) => t !== START && t !== SETTINGS);
    this.setPref("tabs", keep);
  }

  /** 탭 줄이 보여 주는 폴더(이슈 322): 마지막으로 본 대화(또는 새 대화를 시작한 곳)의 폴더 */
  tabFolder = $state<string | null>(null);
  /** 설정을 열기 전에 보던 탭(돌아갈 곳) */
  private settingsBack: string | null = null;

  /** 탭 줄에 보일 탭: 지금 폴더의 대화와 새 대화 탭. 다른 폴더의 탭은 닫히지 않고 그 폴더로 가면 다시 보인다 */
  get shownTabs(): string[] {
    return this.tabs.filter((t) => t === START || t === this.active || homeOf(this.row(t)) === this.tabFolder);
  }

  select(key: string) {
    // 좁은 창에서는 패널이 대화를 덮으니, 다른 대화로 옮기면 걷어 그 대화가 보이게 한다(이슈 483)
    if (key !== this.active) this.panelNarrow = false;
    this.active = key;
    const isChat = key !== SETTINGS && key !== START;
    if (isChat) {
      this.lastChat = key;
      const row = this.row(key);
      if (row) this.tabFolder = homeOf(row) ?? null;
    }
    api.setOpen(isChat ? key : null).catch(() => {});
  }

  /** 미리보기에서 고른 곳: 그 대화를 앞으로 가져오고 입력칸에 넣게 한다(보내지는 않음) */
  onPick(p: { id: string; text: string }) {
    if (!this.row(p.id)) return;
    this.open(p.id);
    this.picked = p;
  }

  /** 단축키로 불렀을 때: 보던 대화가 없으면 최근 대화를 열고 입력창으로 간다(이슈 160) */
  quick() {
    const chat = this.active && this.active !== SETTINGS && this.active !== START;
    if (!chat) {
      if (this.rows.length) this.open(this.rows[0].id);
      else this.openStart();
    }
    this.quickTick += 1;
  }

  open(id: string) {
    if (!this.tabs.includes(id)) {
      // 시작 화면 탭이 열려 있으면 그 자리를 대화가 차지한다
      const at = this.tabs.indexOf(START);
      if (at >= 0) this.tabs[at] = id;
      else this.tabs = [...this.tabs, id];
      this.saveTabs();
    }
    this.select(id);
  }

  /** 기록 남기지 않는 대화로 적던 글·첨부를 버린다(이슈 483): 탭을 닫거나 보통 새 대화로 바꿀 때 거기 섞여 기록에 남지 않게 */
  private dropSecret() {
    if (!this.startSecret) return;
    this.startSecret = false;
    this.startText = "";
    this.startFiles = [];
    this.startKey++;
  }

  openStart(folder: string | null = null, opts: { secret?: boolean } = {}) {
    if (opts.secret === false) this.dropSecret();
    this.startFolder = folder;
    // 받았을 때만 바꾼다: 처음 읽기를 마치며 시작 화면을 다시 열어도 사용자가 켠 값은 그대로(이슈 136 시험)
    if (opts.secret !== undefined) this.startSecret = opts.secret;
    if (folder) this.tabFolder = folder;
    if (!this.tabs.includes(START)) this.tabs = [...this.tabs, START];
    this.select(START);
  }

  /** ＋ 메뉴를 연 단추 아래에 연다. 같은 단추로 다시 누르면 닫는다. 탭 줄 단추는 오른쪽 끝을 맞춘다 */
  toggleNewMenu(from: HTMLElement, align: "left" | "right" = "left") {
    if (this.newMenu?.from === from) return this.closeNewMenu(true);
    const r = from.getBoundingClientRect();
    const left = align === "left" ? r.left : r.right - NEW_MENU_W;
    this.newMenu = { top: r.bottom + 4, left: Math.max(8, Math.min(left, window.innerWidth - NEW_MENU_W - 8)), from };
  }

  /** `back` 이면 연 단추로 포커스를 돌려준다(Esc·같은 단추) */
  closeNewMenu(back: boolean) {
    const from = this.newMenu?.from;
    this.newMenu = null;
    if (back) from?.focus();
  }

  openSettings(page?: string) {
    if (page) this.settingsPage = page;
    // 탭을 만들지 않고 창 안 전체 페이지로 연다(이슈 322). 보던 탭은 그대로 두고 돌아갈 곳으로 기억한다
    if (this.active !== SETTINGS) this.settingsBack = this.active;
    this.select(SETTINGS);
  }

  close(key: string) {
    if (key === SETTINGS) return this.leaveSettings(); // ⌘W: 설정 페이지를 닫는다
    const i = this.tabs.indexOf(key);
    if (i < 0) return;
    if (key === START) this.dropSecret();
    // 기록을 남기지 않는 대화는 탭을 닫으면 지운다(이슈 136). 지우지 못하면(일하는 중) 탭을 남긴다
    if (this.row(key)?.secret) {
      void this.remove(key);
      return;
    }
    this.dropTab(key);
  }

  /** 탭만 닫는다(대화는 그대로) */
  private dropTab(key: string) {
    const i = this.tabs.indexOf(key);
    if (i < 0) return;
    // 닫은 뒤에는 탭 줄에 보이던 이웃 탭으로 간다(다른 폴더의 탭으로 건너뛰지 않는다)
    const shown = this.shownTabs;
    const at = shown.indexOf(key);
    const rest = shown.filter((t) => t !== key);
    this.tabs = this.tabs.filter((t) => t !== key);
    this.saveTabs();
    if (this.active === key) {
      const next = rest[Math.min(Math.max(at, 0), rest.length - 1)];
      // 그 폴더에 남은 탭이 없으면 다른 폴더의 가까운 탭으로 간다(탭이 남았는데 빈 화면이 되지 않게, 이슈 338)
      const other = next ?? this.tabs[Math.min(i, this.tabs.length - 1)];
      if (other) this.select(other);
      else {
        this.active = null;
        api.setOpen(null).catch(() => {});
      }
    }
  }

  /** 폴더를 골라(또는 받은 폴더로) 새 대화를 만들고 연다. 첫 요청(`ask`)이 있으면 여기서 바로 보낸다(이슈 483):
   *  대화 화면이 그려지기를 기다리지 않아 그사이 탭을 옮겨도 보내지고, 못 보내면 그 대화의 쓰던 글로 남는다 */
  async startIn(folder: string, secret = false, ask?: First) {
    if (ask && this.creating) return null; // 만드는 사이 탭을 다녀와 또 보내도 대화가 둘 생기지 않게
    const from = this.active;
    this.creating = !!ask;
    try {
      const id = await api.create(folder, secret).finally(() => (this.creating = false));
      if (ask) {
        // 보내기를 기다리지 않고 비운다: 탭을 다녀왔을 때 안 간 줄 알고 다시 보내지 않게. 못 보내면 아래에서 그 대화에 남긴다
        this.startText = "";
        this.startFiles = [];
        this.startFolder = null;
        this.startSecret = false; // 다음 새 대화는 다시 꺼진 채로
        try {
          await api.send(toInput(id, ask.text, ask.files, ask.meta));
        } catch (e) {
          this.say(errText(e), true);
          await Promise.allSettled([api.saveDraft(id, ask.text), api.setAttaching(id, ask.files)]);
        }
      } else this.dropSecret();
      await this.refresh();
      if (!ask || this.active === from) this.open(id); // 보내는 사이 다른 탭으로 갔으면 끌어오지 않는다
      else if (secret) {
        // 기록 남기지 않는 대화는 탭을 닫을 때 지워진다. 탭 없이 남지 않게 보던 화면은 두고 탭만 만든다
        const closed = !this.tabs.includes(START);
        this.tabs = [...this.tabs, id];
        this.saveTabs();
        if (closed) this.close(id); // 보내는 사이 새 대화 탭을 닫았으면 그 대화도 지운다
      }
      return id;
    } catch (e) {
      this.say(errText(e), true);
      return null;
    }
  }

  async newChat() {
    this.openStart();
  }

  async remove(id: string) {
    this.cancelResume(id);
    this.removing.add(id);
    try {
      await api.remove(id);
      this.drafts.delete(id);
      this.dropTab(id);
      await this.refresh();
    } catch (e) {
      this.say(errText(e), true);
    } finally {
      this.removing.delete(id);
    }
  }

  /** 처음 초점은 '예'에 두지 않는다(이슈 427). mode "danger" 는 되돌릴 수 없는 확인(기본 포커스 '아니오', 빨간 확인 단추, 이슈 431) */
  ask(text: string, yes = t("확인"), no = t("취소"), mode: AskMode = "normal", still?: () => boolean): Promise<boolean> {
    // 떠 있는 창을 덮지 않고 그 답 뒤에 이어서 보인다(이슈 397). 기다리는 사이 물을 까닭이 없어졌으면(still 이 거짓) '아니오'로 끝낸다
    return new Promise((resolve) => {
      this.askQueue.push({ text, yes, no, mode, still, resolve });
      if (!this.asking) this.nextAsk();
    });
  }

  answer(v: boolean) {
    const a = this.asking;
    this.asking = null;
    a?.resolve(v);
    this.nextAsk();
  }

  private nextAsk() {
    while (!this.asking && this.askQueue.length) {
      const a = this.askQueue.shift()!;
      if (a.still && !a.still()) a.resolve(false);
      else this.asking = a;
    }
  }

  /** 설정을 닫고 보던 대화(없으면 시작 화면)로 돌아간다 */
  leaveSettings() {
    if (this.active !== SETTINGS) return;
    const open = (k: string | null) => (k && this.tabs.includes(k) ? k : null);
    const back = open(this.settingsBack) ?? open(this.lastChat) ?? this.shownTabs.find((t) => t !== SETTINGS) ?? null;
    this.settingsBack = null;
    if (back) this.select(back);
    else this.openStart();
  }

  /** 새 버전 확인. 찾으면 미리 받아 둔다(이슈 390) */
  async checkUpdates() {
    this.canInstall = await api.updateCanInstall().then((v) => !!v).catch(() => false);
    try {
      this.update = (await api.updateCheck()) ?? null;
    } catch {
      return;
    }
    await this.prepareUpdate();
  }

  /** 설정 '새 버전 미리 받아 두기'가 켜져 있으면 뒤에서 받아 두고, 일하는 대화가 없을 때 다시 켤지 한 번 묻는다.
   *  뒤에서 받다 실패하면 조용히 넘긴다: 목록·정보 페이지의 단추는 그대로 쓸 수 있다(설계서 '앱 안 업데이트') */
  async prepareUpdate() {
    if (!this.update || !this.canInstall || !this.prefsOk || this.prefs.auto_update === false || this.installing !== null) return;
    const v = await api.updatePrepare().catch(() => null);
    if (!v || !this.update) return;
    // 받는 동안 스위치를 껐으면 받은 것을 버린다(2회차 리뷰). 앞 검사로 좁혀진 타입을 기다린 뒤 다시 넓혀 읽는다
    if ((this.prefs.auto_update as boolean | undefined) === false) {
      void api.updateDiscard().catch(() => {});
      return;
    }
    // 엔진 확인(하루 한 번 저장)보다 받아 둔 것이 새것이면 그 버전을 보여 준다: 창·단추의 번호가 둘로 갈리지 않게(코드 리뷰)
    if (this.update.version !== v) this.update = { version: v, url: `${REPO_PAGE}/releases/latest` };
    this.updateReady = v;
    // 일하는 중이면 다시 켜면 멈추므로 묻지 않는다. 끝난 뒤 목록 아래 단추로 바꾼다.
    // 다른 확인 창 뒤에서 기다렸을 수 있어 보이기 직전에 본다
    const still = () => {
      if (this.asked === v || this.updateReady !== v || this.installing !== null) return false;
      if (this.rows.some((r) => r.live || r.status === "running" || r.status === "queued")) return false;
      this.asked = v;
      return true;
    };
    const go = await this.ask(t("새 버전 {v} 을 받아 두었어요. 지금 다시 켜서 바꿀까요?\n대화 기록은 그대로 남아요.", { v }), t("다시 켜기"), t("나중에"), "normal", still);
    if (go) await this.openUpdate();
  }

  /** 새 버전 받기: 앱 안 업데이트를 쓸 수 있으면 받아 설치하고 다시 켠다(이슈 251), 아니면 릴리스 페이지를 연다 */
  async openUpdate() {
    if (!this.update) return;
    if (!this.canInstall) {
      api.openUrl(this.update.url).catch((e) => this.say(errText(e), true));
      return;
    }
    if (this.installing !== null) return;
    this.installing = 0;
    try {
      await api.updateInstall(this.update.version);
    } catch (e) {
      this.say(errText(e), true);
      // 받기·확인에 실패했으면 단추를 '새 버전 받기'(릴리스 페이지)로 되돌린다. 일하는 중이라 거절한 것은 그대로
      this.canInstall = await api.updateCanInstall().catch(() => false);
      // 일하는 중이라 거절됐으면 엔진은 받은 파일을 남긴다: 단추를 '다시 켜기'로 맞춘다(코드 리뷰)
      this.updateReady = this.canInstall ? await api.updateReadyVersion().catch(() => null) : null;
    } finally {
      this.installing = null;
    }
  }

  /** 한도가 풀리면 다시 보내기로 한 대화(대화 → 보낼 시각, 유닉스 초). Calcifer 가 켜져 있는 동안만 기다린다(#120 P1-5) */
  resume = $state<Record<string, number>>({});
  private resumeTimers: Record<string, ReturnType<typeof setTimeout>> = {};

  /** 예약은 화면(Chat)이 아니라 여기서 보낸다: 탭을 바꿔 대화 화면이 새로 만들어져도 남게(사용자 리뷰).
   *  파일은 지금 상태 그대로 두고, 그때 고른 AI·모델·생각할 시간으로 보낸다 */
  resumeAt(id: string, at: number, job: { index: number; text: string; files: string[]; body: string }) {
    this.cancelResume(id);
    this.resume[id] = at;
    // 풀린 시각에 딱 맞추면 아직 막혀 있을 수 있어 30초 여유를 둔다. setTimeout 최대(약 24일)를 넘지 않게
    const ms = Math.min(Math.max(0, at * 1000 - Date.now()) + 30_000, 2 ** 31 - 1);
    this.resumeTimers[id] = setTimeout(() => {
      delete this.resume[id];
      delete this.resumeTimers[id];
      void this.fireResume(id, job);
    }, ms);
  }

  private async fireResume(id: string, job: { index: number; text: string; files: string[]; body: string }) {
    const service = this.prefs.service ?? "Claude Code";
    const model = this.prefs.model ?? null;
    let label = "기본 모델"; // i18n-ok: 엔진에 저장하는 모델 이름(목록 줄이 이 값과 비교함)
    try {
      label = (await api.models(service, this.accountOf(service))).find((m) => m.value === model)?.label ?? label;
    } catch {
      // 모델 이름을 못 읽어도 보내기는 한다
    }
    try {
      // i18n-ok: 엔진에 넘기는 말투 값
      await api.send({ id, text: job.text, service, model, model_label: label, effort: this.prefs.effort ?? "자동", files: job.files, rewind: job.index, rewind_body: job.body });
      this.say(t("한도가 풀려 예약한 요청을 다시 보냈어요."));
    } catch (e) {
      this.say(t("예약한 요청을 보내지 못했어요. {err}", { err: errText(e) }), true);
    }
  }

  /** 예약 지우기. tell 이면 지웠다고 알린다(그 대화에서 다른 요청을 보낼 때) */
  cancelResume(id: string, tell = false) {
    const had = id in this.resume;
    clearTimeout(this.resumeTimers[id]);
    delete this.resumeTimers[id];
    delete this.resume[id];
    if (had && tell) this.say(t("한도가 풀리면 보내기로 한 예약을 취소했어요."));
  }

  /** 설치·로그인 진행을 받는다. 늦게 온 것은 버리고, 로그인을 마치면 한 번 알린다(띠가 먼저 닫혀도 놓치지 않게) */
  onSetup(key: string, next: SetupState) {
    const cur = this.setup[key];
    if (cur && next.seq <= cur.seq) return;
    this.setup[key] = next;
    if (cur?.phase === "logging" && next.phase === "idle" && next.job === "login" && !next.failed && !next.cancelled && next.message) this.say(next.message);
  }

  /** 최근 오류 알림 10개(문제 알리기 글에 붙임, 이슈 160). 이 컴퓨터 메모리에만 */
  /** 최근 오류(문제 알리기 글에 담음). $state 라 문제 알리기 페이지를 연 뒤 생긴 오류도 담긴다(이슈 418) */
  errors = $state<{ at: number; text: string }[]>([]);

  say(text: string, error = false) {
    this.toast = { text, error };
    if (error) this.errors = [...this.errors, { at: Date.now(), text }].slice(-10);
    const mine = this.toast;
    setTimeout(() => {
      if (this.toast === mine) this.toast = null;
    }, 4200);
  }
}

export const ui = new Ui();
