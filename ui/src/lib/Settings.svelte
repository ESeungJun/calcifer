<script lang="ts">
  import { tick, untrack } from "svelte";
  import More from "./More.svelte";
  // 창 안 설정 페이지(#99). 메뉴는 왼쪽 패널(Sidebar)이 설정 메뉴로 바뀌어 보여 준다.
  import ServiceSetup from "./ServiceSetup.svelte";
  import NodeSetup from "./NodeSetup.svelte";
  import {
    api, errText, hasLimits, limitKey, multiAccount, svcKind, type Account, type AppInfo, type Limits, type Choice, type ExtItem, type ShopShelf, type LinkView, type MemoryView, type Readiness, type ServiceId,
    type Who,
    type MessengerView,
    type RemoteView,
    type ToolMode,
    type DesktopApp,
    type GhUpdate,
    type Prereq,
  } from "../app";
  import Icon from "./Icon.svelte";
  import { LANGS, lang, t, tk } from "../i18n/index.svelte";
  import { LINK_CARDS, cardOf, guideOf, helperFacts, type LinkCard } from "./linkcards";
  import ServiceIcon from "./ServiceIcon.svelte";
  import { installs } from "./installs.svelte";
  import Switch from "./Switch.svelte";
  import { SETTINGS_PAGES, ui } from "./store.svelte";
  import { isMac } from "./os";
  import { ago } from "./time";
  import { copyText } from "./clipboard";
  import { bugReport, ISSUE_PAGE, REPO_PAGE } from "./report";
  import { MAX_SITES, siteOrigin } from "./sites";
  import { MAX_APPS } from "./apps";
  import { leftShort, windowName } from "./UsageBar.svelte";

  // 창을 닫을 때 고른 값마다 무엇이 일어나는지(#155). 아이콘 자리·끝내는 법은 OS 마다 다르다
  // 스킬·에이전트 줄의 종류·범위(엔진 값)를 화면 말로. 하나짜리 꼬리표라 n: 1
  const EXT_WORDS: readonly string[] = [tk("스킬"), tk("에이전트"), tk("모든 폴더"), tk("이 폴더")];
  const extWord = (v: string) => (EXT_WORDS.includes(v) ? t(v, { n: 1 }) : v);
  const place = $derived(isMac ? t("메뉴 막대") : t("작업 표시줄 오른쪽 아래"));
  const CLOSE_SUB = $derived({
    auto: t("AI 가 작업 중이면 {place}에 남아 끝까지 일하고, 다 끝나면 Calcifer 도 끝나요.", { place }),
    tray: isMac
      ? t("일이 없어도 {place}에 남아요. 완전히 끝내려면 ⌘Q 를 눌러요.", { place })
      : t("일이 없어도 {place}에 남아요. 완전히 끝내려면 아이콘 메뉴의 '끝내기'를 눌러요.", { place }),
    quit: t("바로 끝내요. 일하는 대화가 있으면 먼저 물어봐요."),
  });

  /** 확인 방식(이슈 149), 기본은 꼼꼼히 */
  const mode = $derived(ui.prefs.confirm ?? "careful");
  const title = $derived.by(() => {
    const p = SETTINGS_PAGES.find(([k]) => k === ui.settingsPage)?.[1];
    return p ? t(p) : t("설정");
  });
  const LEAD: Record<string, string> = {
    general: tk("AI 서비스 연결 상태와 새 요청의 기본값을 정해요."),
    control: tk("AI 가 웹에서 찾아보거나 웹사이트·컴퓨터 앱을 대신 쓸지 정해요. 조작은 허용한 곳만, 계획을 확인해 주신 뒤에만 해요."),
    remote: tk("이 컴퓨터 앞에 없을 때 휴대폰이나 메신저로 일을 확인하고 맡겨요."),
    screen: tk("Calcifer 의 모양을 정해요."),
    usage: tk("서비스별 요금제 사용량이에요. AI 가 답할 때 함께 알려 주는 값이에요."),
    memory: tk("답의 말투·형식을 맞추려고 기억하는 취향이에요. 개인정보·비밀값은 기억하지 않고, 이 컴퓨터에만 저장돼요."),
    links: tk("노션·구글 드라이브 같은 바깥 서비스를 AI 가 쓰게 연결해요. 열쇠 값은 이 컴퓨터에만 저장되고 화면에는 가려서 보여요."),
    extensions: tk("스킬은 반복하는 작업 방법, 에이전트는 일을 나눠 맡는 도우미예요. 대화에서 \"이런 일을 자주 해요\"라고 적으면 AI 가 알맞은 것을 추천해 이 폴더에 만들어 줘요."),
    about: tk("버전과 기록 폴더, 단축키예요."),
  };
  const svcKey = svcKind;
  let models = $state<Choice[]>([{ label: tk("기본 모델"), value: null }]);
  let ready = $state<Record<string, Readiness | "checking">>({});
  // 웹사이트 대신 조작(이슈 148)
  let siteText = $state("");
  const browseSites = $derived(ui.prefs.browse_sites ?? []);
  function addSite() {
    const o = siteOrigin(siteText);
    if (!o) return ui.say(t("사이트 주소로 읽지 못했어요. 예: naver.com"), true);
    if (browseSites.includes(o)) return ui.say(t("이미 허용한 사이트예요."));
    if (browseSites.length >= MAX_SITES) return ui.say(t("사이트는 {n}곳까지 허용할 수 있어요.", { n: MAX_SITES }), true);
    ui.setPref("browse_sites", [...browseSites, o]);
    siteText = "";
  }
  // 컴퓨터 앱 대신 조작(이슈 256·296): 설치된 앱에서 골라 번들 ID 로 저장한다. 허락할 수 없는 앱은 엔진이 목록에서 뺀다
  // 이 컴퓨터에서 쓸 수 있는지(모르면 null: 확인되기 전에는 고르기 단추를 그리지 않는다)
  let appsOk = $state<boolean | null>(null);
  const desktopApps = $derived((ui.prefs.desktop_apps ?? []).filter((a): a is DesktopApp => typeof a !== "string"));
  let installed = $state<DesktopApp[] | null>(null);
  let picking = $state(false);
  let appQuery = $state("");
  const choices = $derived(
    (installed ?? []).filter(
      (a) => !desktopApps.some((d) => d.bundle.toLowerCase() === a.bundle.toLowerCase()) && a.name.toLowerCase().includes(appQuery.trim().toLowerCase()),
    ),
  );
  $effect(() => {
    api.desktopSupported().then((v) => (appsOk = v === true)).catch(() => (appsOk = false));
  });
  // 웹사이트 대신 조작에 있어야 하는 것(Chrome·Node.js 18 이상, 이슈 404)
  let prereq = $state<Prereq | null>(null);
  const loadPrereq = () => api.prereqStatus().then((v) => (prereq = v ?? null)).catch(() => (prereq = null));
  $effect(() => {
    if (ui.settingsPage === "control") void loadPrereq();
  });
  // 내려받기 페이지·설치 창에서 돌아오면 다시 본다
  const onFocusPrereq = () => ui.settingsPage === "control" && prereq && !(prereq.chrome && prereq.node_major >= 18) && loadPrereq();
  // 앱이 받아 둔 gh 의 새 버전(이슈 417). 바꾸고 나면 다시 본다. 인터넷이 안 되면 조용히 넘어간다
  const ghUp = installs.ghUpdate;
  let ghNew = $state<GhUpdate | null>(null);
  $effect(() => {
    if (ui.settingsPage !== "about") return;
    void ghUp.done;
    ghNew = null; // 바꾼 뒤 다시 묻는 동안 옛 안내를 남기지 않는다
    let live = true;
    api.ghUpdateCheck().then((v) => live && (ghNew = v ?? null), () => {});
    void untrack(() => ghUp.sync());
    return () => (live = false);
  });
  // #296 전에 이름 글자로 저장한 목록은 한 번 번들 ID 로 옮기고, 못 옮긴 이름은 알린다
  $effect(() => {
    if (!appsOk || !(ui.prefs.desktop_apps ?? []).some((a) => typeof a === "string")) return;
    api
      .desktopMigrate()
      .then(([list, lost]) => {
        ui.prefs.desktop_apps = list;
        if (lost.length) ui.say(t("이 앱은 다시 골라 주세요: {apps}", { apps: lost.join(", ") }), true);
      })
      .catch((e) => ui.say(errText(e), true));
  });
  async function openPicker() {
    picking = true;
    appQuery = "";
    if (installed) return;
    try {
      installed = await api.desktopInstalled();
    } catch (e) {
      installed = [];
      ui.say(errText(e), true);
    }
  }
  // 창 읽기도 확인 받기(이슈 298): 켠 값만 적는다
  function setReadAsk(app: DesktopApp, on: boolean) {
    ui.setPref("desktop_apps", desktopApps.map((x) => (x.bundle !== app.bundle ? x : on ? { name: x.name, bundle: x.bundle, read_ask: true as const } : { name: x.name, bundle: x.bundle })));
  }
  function addApp(a: DesktopApp) {
    if (desktopApps.length >= MAX_APPS) return ui.say(t("앱은 {n}개까지 허용할 수 있어요.", { n: MAX_APPS }), true);
    ui.setPref("desktop_apps", [...desktopApps, a]);
  }
  // 휴대폰에서 보기(이슈 156·399). 앱을 끄면 함께 꺼진다
  let remote = $state<RemoteView | null>(null);
  let remoteBusy = $state(false);
  // 늦게 온 응답이 방금 한 조작 결과를 덮지 않게 마지막 요청만 반영한다
  let remoteSeq = 0;
  async function remoteDo(f: () => Promise<RemoteView>, quiet = false) {
    const n = ++remoteSeq;
    if (!quiet) remoteBusy = true;
    try {
      const v = await f();
      if (n === remoteSeq) remote = v;
    } catch (e) {
      if (!quiet) {
        ui.say(errText(e), true);
        // 끊기는 됐는데 저장만 못 한 경우처럼 화면과 실제가 다를 수 있다
        remoteDo(api.remoteGet, true);
      }
    } finally {
      if (!quiet) remoteBusy = false;
    }
  }
  $effect(() => {
    remoteDo(api.remoteGet, true);
  });
  /** 이름이 같은 휴대폰이 여럿이면 추가한 날로 가린다 */
  function phoneName(p: RemoteView["phones"][number]): string {
    const same = (remote?.phones ?? []).filter((x) => x.name === p.name).length > 1;
    const day = new Date(p.added * 1000).toLocaleDateString(lang(), { month: "long", day: "numeric" });
    return same ? t("{name} ({day} 추가)", { name: p.name, day }) : p.name;
  }
  // 이 페이지를 보는 동안 3초마다 살펴, 묶인 휴대폰·바뀐 주소가 바로 보인다
  const remoteWaiting = $derived(ui.settingsPage === "remote" && !!remote?.on);
  $effect(() => {
    if (!remoteWaiting) return;
    const id = setInterval(() => !remoteBusy && remoteDo(api.remoteGet, true), 3000);
    return () => clearInterval(id);
  });
  /** 메신저로 일 맡기기(이슈 247) */
  let msgr = $state<MessengerView | null>(null);
  let botToken = $state("");
  let msgrBusy = $state(false);
  // 늦게 온 응답이 사용자가 방금 한 조작 결과를 덮지 않게 마지막 요청만 반영한다
  let msgrSeq = 0;
  function msgrRefresh() {
    const n = ++msgrSeq;
    api.messengerGet().then((v) => { if (n === msgrSeq) msgr = v; }).catch(() => {});
  }
  $effect(() => {
    if (ui.settingsPage === "remote") msgrRefresh();
  });
  // 코드를 보내 묶이길 기다리는 동안만 3초마다 살핀다
  const msgrWaiting = $derived(ui.settingsPage === "remote" && !!msgr?.code);
  $effect(() => {
    if (!msgrWaiting) return;
    const id = setInterval(msgrRefresh, 3000);
    return () => clearInterval(id);
  });
  async function msgrDo(f: () => Promise<MessengerView | void>) {
    msgrBusy = true;
    const n = ++msgrSeq;
    try {
      const v = (await f()) ?? (await api.messengerGet());
      if (n === msgrSeq) msgr = v;
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      msgrBusy = false;
    }
  }
  function msgrConnect() {
    const token = botToken.trim();
    if (!token) return;
    msgrDo(async () => {
      const v = await api.messengerConnect(token);
      botToken = "";
      return v;
    });
  }
  async function msgrPick() {
    const folder = await api.pickFolder().catch(() => null);
    if (folder) msgrDo(() => api.messengerFolder(folder));
  }
  let dataDir = $state<string | null>(null);
  let info = $state<AppInfo | null>(null);
  /** 문제 알리기(이슈 160) */
  let what = $state("");
  const report = $derived(bugReport({ what, version: ui.version, os: info?.os ?? "", arch: info?.arch ?? "", errors: ui.errors, crashes: info?.crashes }));
  async function sendReport() {
    if (await copyText(report, t("알림 글을 복사했어요. GitHub 페이지에 붙여 넣어 주세요."))) api.openUrl(ISSUE_PAGE).catch((e) => ui.say(errText(e), true));
  }
  let checking = $state(false);

  // 지금 보는 대화의 폴더(스킬·에이전트 '이 폴더' 칸에 쓴다)
  const folder = $derived(ui.rows.find((r) => r.id === ui.lastChat)?.folder ?? null);

  let memory = $state<MemoryView | null>(null);
  let memText = $state("");
  let editing = $state<number | null>(null);
  let editText = $state("");
  let links = $state<LinkView[]>([]);
  let linkText = $state("");
  let probing = $state<string | null>(null);
  /** 브라우저 로그인을 기다리는 연결(이슈 234) */
  let logging = $state<string | null>(null);
  let fills = $state<Record<string, string>>({});
  let ext = $state<{ items: ExtItem[]; unread: string[] } | null>(null);
  const now = $derived(ui.now);

  $effect(() => {
    api.models(ui.prefs.service ?? "Claude Code").then((m) => (models = m)).catch(() => {});
  });

  function recheck() {
    for (const sv of ui.services) {
      ready[sv.id] = "checking";
      api.readiness(sv.id).then((r) => { ready[sv.id] = r; loadWho(sv.id, sv.id, null, r); }).catch(() => (ready[sv.id] = "unknown"));
    }
    ui.loadAccounts().then(() => ui.accounts.forEach(checkAccount));
  }

  // ── 계정 여러 개(이슈 252) ──
  /** 계정마다 로그인 상태(키는 계정 id) */
  let accReady = $state<Record<string, Readiness | "checking">>({});
  const accServices = $derived(ui.services.filter((s) => multiAccount(s.id)));
  let addService = $state<ServiceId>("Claude Code");
  let addName = $state("");
  let renaming = $state<string | null>(null);
  let renameText = $state("");
  const svcName = (id: ServiceId) => ui.services.find((s) => s.id === id)?.name ?? id;

  /** 로그인한 사람(메일·요금제). 키는 기본 계정이면 서비스 id, 더한 계정이면 계정 id(이슈 324) */
  let who = $state<Record<string, Who | null>>({});
  function loadWho(key: string, service: ServiceId, account: string | null, r: Readiness) {
    if (r !== "ready") { delete who[key]; return; }
    api.whoami(service, account).then((w) => (who[key] = w ?? null)).catch(() => (who[key] = null));
  }
  const planName = (p: string) => p.charAt(0).toUpperCase() + p.slice(1);
  /** 기본 계정을 보일 서비스: 계정을 여러 개 둘 수 있고 설치된 것. 확인하는 동안에도 줄을 둬서 목록이 튀지 않게 */
  const baseServices = $derived(accServices.filter((sv) => ready[sv.id] !== "missing"));

  function checkAccount(a: Account) {
    accReady[a.id] = "checking";
    api.readiness(a.service, a.id).then((r) => { accReady[a.id] = r; loadWho(a.id, a.service, a.id, r); }).catch(() => (accReady[a.id] = "unknown"));
  }

  async function addAccount() {
    const name = addName.trim();
    if (!name) return;
    const service = accServices.some((s) => s.id === addService) ? addService : accServices[0]?.id;
    if (!service) return;
    try {
      const a = await api.accountAdd(service, name);
      addName = "";
      await ui.loadAccounts();
      checkAccount(a);
      ui.say(t("'{name}' 계정을 추가했어요. 로그인하면 입력창에서 고를 수 있어요.", { name: a.name }));
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function saveRename(a: Account) {
    const name = renameText.trim();
    if (!name || name === a.name) {
      renaming = null;
      return;
    }
    try {
      await api.accountRename(a.id, name);
      renaming = null;
      await ui.loadAccounts();
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function removeAccount(a: Account) {
    if (!(await ui.ask(t("'{name}' 계정을 지울까요? 이 계정의 로그인도 함께 지워져요. 다시 쓰려면 새로 추가해 로그인해야 해요.", { name: a.name }), t("지우기"), t("취소"), "danger"))) return;
    try {
      const clean = await api.accountRemove(a.id);
      await ui.loadAccounts();
      ui.say(clean
        ? t("'{name}' 계정을 지웠어요.", { name: a.name })
        : t("'{name}' 계정을 지웠어요. 로그아웃을 끝내지 못해 이 컴퓨터에 로그인 정보 일부가 남았을 수 있어요.", { name: a.name }), !clean);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function checkUpdate() {
    checking = true;
    try {
      ui.update = await api.updateCheck(true);
      ui.say(ui.update ? t("새 버전 {version} 이 있어요.", { version: ui.update.version }) : t("지금 쓰는 버전이 가장 새 버전이에요."));
      void ui.prepareUpdate();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      checking = false;
    }
  }

  const READY: Record<string, [string, "ok" | "bad" | "plain"]> = {
    ready: [tk("쓸 수 있음"), "ok"], missing: [tk("설치 안 됨"), "bad"], logged_out: [tk("로그인 필요"), "bad"],
    unknown: [tk("확인 못 함"), "plain"], checking: [tk("확인 중"), "plain"],
  };

  // 다른 화면이 짚어 준 자리(한도 카드의 '자동으로 넘기기 설정', 이슈 481)로 옮긴다
  $effect(() => {
    const spot = ui.settingsSpot;
    if (!spot) return;
    ui.settingsSpot = null;
    void tick().then(() => {
      const el = document.getElementById(spot);
      el?.scrollIntoView?.({ block: el.matches(".sec") ? "start" : "center" });
      (el?.querySelector("select") ?? el?.querySelector("button"))?.focus();
    });
  });

  // 사용량을 다 쓰면(이슈 481): 묻지 않고 넘길 AI
  const nextAi = $derived(ui.prefs.auto_handoff ?? null);
  const mainAi = $derived<ServiceId>(ui.prefs.service ?? "Claude Code");
  const offAi = (s: ServiceId) => {
    const a = ui.accountOf(s);
    const r = a ? accReady[a] : ready[s];
    return r === "missing" || r === "logged_out";
  };
  const nextInfo = $derived(ui.services.find((s) => s.id === nextAi));
  const nextOthers = $derived(ui.services.filter((s) => s.id !== mainAi));
  /** 고를 것이 없어 잠근다. 이미 골라 둔 값은 바꿀 수 있게 둔다 */
  const nextLocked = $derived(!nextAi && !!ui.services.length && nextOthers.every((s) => offAi(s.id)));
  // 다 만든 뒤 안전 점검을 맡길 AI(이슈 482)
  const checkAi = $derived(ui.prefs.check_ai ?? null);
  const checkInfo = $derived(ui.services.find((s) => s.id === checkAi));
  const checkLocked = $derived(!checkAi && !!ui.services.length && nextOthers.every((s) => offAi(s.id)));
  const toServices = () => (ui.settingsSpot = "ai-services");

  $effect(() => {
    const p = ui.settingsPage;
    if (p === "general") recheck();
    if (p === "about") api.appInfo().then((i) => { info = i; dataDir = i?.data_dir ?? null; }).catch(() => {});
    if (p === "usage") recheck();
    if (p === "usage") ui.loadLimits();
    if (p === "memory") loadMemory();
    if (p === "links") loadLinks();
    if (p === "extensions") { loadExt(); loadShop(); }
  });

  async function act(f: () => Promise<unknown>, done?: string) {
    try {
      await f();
      if (done) ui.say(done);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  const loadMemory = () => api.memory().then((m) => (memory = m)).catch(() => {});
  const loadLinks = () => api.links().then((l) => (links = l)).catch(() => {});
  const loadExt = () => api.extList(folder).then((x) => (ext = x)).catch(() => {});
  // 스킬 모음(이슈 147): 꾸러미(직무)를 고르고, 미리 본 뒤 더한다
  let shop = $state<ShopShelf[]>([]);
  let role = $state("");
  const roles = $derived([...new Set(shop.map((s) => s.role))]);
  const shelf = $derived(shop.filter((s) => s.role === (role || roles[0])));
  const loadShop = () => api.shopList().then((x) => (shop = x)).catch(() => {});
  async function addSkills(names: string[]) {
    try {
      const [added, skipped] = await api.shopInstall(names);
      await Promise.all([loadShop(), loadExt()]);
      const parts = [];
      if (added.length) parts.push(t("{names} 을(를) 추가했어요. 입력창에 / 를 치면 부를 수 있어요.", { names: added.join(", ") }));
      if (skipped.length) parts.push(t("{names} 은(는) 이미 있어서 그대로 두었어요.", { names: skipped.join(", ") }));
      ui.say(parts.join(" "));
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  function left(at: number | null) {
    if (!at) return "";
    return t("{left} 후 초기화", { left: leftShort(at, now) });
  }



  async function addMemory() {
    const text = memText.trim();
    if (!text) return;
    await act(async () => {
      await api.memoryAdd(text);
      memText = "";
      await loadMemory();
    });
  }

  async function saveEdit(i: number) {
    await act(async () => {
      await api.memoryEdit(i, editText);
      editing = null;
      await loadMemory();
    });
  }

  /** 엔진 `tool_name_ok` 와 같은 규칙. 어긋난 이름의 도구는 엔진이 늘 막으니 고르지 못하게 한다(이슈 452) */
  const named = (name: string) => /^[A-Za-z0-9_-]{1,64}$/.test(name);
  const MODES: { value: ToolMode; label: string }[] = [
    { value: "auto", label: tk("그냥 쓰기") },
    { value: "ask", label: tk("확인한 뒤에만") },
    { value: "block", label: tk("막기") },
  ];

  async function addCard(c: LinkCard) {
    await act(async () => {
      await api.linkAdd(c.config);
      await loadLinks();
      ui.say(t("{name} 연결을 추가했어요. 아래에서 토큰을 넣고 '연결 확인'을 눌러 주세요.", { name: c.title }));
    });
  }

  // 연결하기(이슈 348): 연결을 더해 두고, AI 가 한 단계씩 알려 주는 도우미 대화를 연다. 토큰은 그 대화의 연결 칸에만 넣는다
  let starting = $state(false);
  async function startHelper(c: LinkCard) {
    // 빨리 두 번 누르면 같은 연결이 이름만 바뀌어 또 더해진다: 진행 중에는 받지 않고, 목록은 새로 읽어 판단한다
    if (starting) return;
    starting = true;
    try {
      await act(async () => {
      const mine = (await api.links()).find((l) => l.name === c.name);
      // 이름만 같은 다른 서버가 이미 있으면 돕지 않는다(공식 토큰을 그 서버에 넣게 되므로)
      if (mine && !cardOf(mine.name, mine.summary, mine.kind)) {
        ui.say(t("'{name}' 이름의 연결이 다른 주소로 이미 있어요. 그 연결을 지우거나 이름을 바꾼 뒤 다시 눌러 주세요.", { name: c.name }), true);
        return;
      }
      if (!mine) await api.linkAdd(c.config);
      await loadLinks();
      const [id, fresh] = await api.linkHelperStart(c.name, t("{name} 연결 도우미", { name: c.title }), helperFacts(c));
      // 대화를 먼저 연다: 첫 요청이 실패해도 빈 대화가 목록에만 남지 않고, 연결 칸은 그 대화에서 바로 쓸 수 있다
      ui.open(id);
      // 하던 도우미 대화가 있으면 그 대화로 돌아가기만 한다(비어 있을 때만 첫 요청을 보낸다)
      // i18n-ok: 엔진에 넘기는 생각할 시간 값
      if (fresh) await api.send({ id, text: t("{name} 연결을 도와줘", { name: c.title }), service: ui.prefs.service ?? "Claude Code", model: ui.prefs.model ?? null, model_label: await modelLabel(), effort: ui.prefs.effort ?? "자동", files: [], guide: "", readonly: true });
      });
    } finally {
      starting = false;
    }
  }

  async function addLink() {
    await act(async () => {
      const names = await api.linkAdd(linkText);
      linkText = "";
      await loadLinks();
      ui.say(t("연결을 추가했어요: {names}. '연결 확인'으로 켜지는지 봐 주세요.", { names: names.join(", ") }));
    });
  }

  async function importLinks() {
    await act(async () => {
      const names = await api.linkImport();
      await loadLinks();
      ui.say(names.length ? t("Claude Code 에서 가져왔어요: {names}", { names: names.join(", ") }) : t("가져올 연결이 없어요."));
    });
  }

  async function probe(l: LinkView) {
    if (l.needs_ok && !(await ui.ask(t("'{program}' 프로그램을 이 컴퓨터에서 실행해 연결을 확인해요. 믿을 수 있는 설정일 때만 진행해 주세요. 확인한 뒤에는 AI 도 이 연결을 써요.", { program: l.program }), t("실행해서 확인"), t("취소")))) return;
    probing = l.name;
    try {
      const out = await api.linkProbe(l.name, l.needs_ok);
      if (out.ok) ui.say(t("연결됐어요. 도구 {n}개를 쓸 수 있어요.", { n: out.tools.length }));
      else ui.say(out.problem || t("연결하지 못했어요."), true);
      await loadLinks();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      probing = null;
    }
  }

  // 브라우저 로그인(이슈 234): 그 AI 도구가 로그인 창을 열고, 허락하면 그 AI 대화에서 이 연결을 써요
  async function login(l: LinkView, service: ServiceId, label: string) {
    logging = l.name;
    ui.say(t("브라우저에서 로그인 창이 열려요. 허용하면 {service} 대화에서 '{name}' 을 쓸 수 있어요.", { service: label, name: l.name }));
    try {
      await api.linkLogin(l.name, service);
      ui.say(t("로그인했어요. 이제 {service} 대화에서 '{name}' 을 써요.", { service: label, name: l.name }));
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      logging = null;
    }
  }

  async function fill(l: LinkView, place: string, key: string) {
    const k = `${l.name}/${place}/${key}`;
    await act(async () => {
      await api.linkFill(l.name, place, key, fills[k] ?? "");
      fills[k] = "";
      await loadLinks();
    }, t("저장했어요."));
  }

  // 사람이 알아야 할 순서만 쉬운 말로(1.x 「일하는 순서」 창, F11). AI 지시문과는 따로 둔다
  const WORKFLOW = [
    [tk("먼저 읽고 답해요"), tk("질문이면 폴더를 읽기만 하고 답해요. 파일은 바꾸지 않아요.")],
    [tk("바꿀 일이 있으면 먼저 물어봐요"), tk("무엇을 어떻게 바꿀지 대화 안 카드로 보여 드리고 '변경 시작'을 누르셔야 바꿔요. 설정 › 일반 › 확인 방식에서 '믿고 맡기기'로 바꾸면 바로 바꿔요.")],
    [tk("바꾸기 전에 사본을 남겨요"), tk("마음에 안 들면 변경 요약 카드의 '변경 되돌리기'로 원래대로 돌릴 수 있어요.")],
    [tk("설계하고, 만들고, 안전한지 살펴봐요"), tk("같은 폴더에서 세 번 바꿀 때마다 한 번은 코드도 정리해요.")],
  ] as const;

  let wish = $state("");
  /** 말풍선 아래 표시할 모델 이름(입력창과 같은 목록에서 찾는다) */
  async function modelLabel(): Promise<string> {
    const service = ui.prefs.service ?? "Claude Code";
    const list = await api.models(service).catch(() => []);
    // i18n-ok: 엔진에 저장하는 모델 이름(목록 줄이 이 값과 비교함)
    return list.find((m) => m.value === (ui.prefs.model ?? null))?.label ?? "기본 모델";
  }

  async function advise() {
    const id = ui.lastChat;
    const text = wish.trim();
    if (!text) return;
    if (!id) return ui.say(t("결과를 받을 대화를 먼저 열어 주세요."), true);
    await act(async () => {
      const guide = await api.extAdvise();
      // i18n-ok: 엔진에 넘기는 생각할 시간 값
      await api.send({ id, text, service: ui.prefs.service ?? "Claude Code", model: ui.prefs.model ?? null, model_label: await modelLabel(), effort: ui.prefs.effort ?? "자동", files: [], guide, readonly: false });
      wish = "";
      ui.open(id);
    });
  }

  async function checkup() {
    const id = ui.lastChat;
    if (!id) return ui.say(t("점검 결과를 받을 대화를 먼저 열어 주세요."), true);
    await act(async () => {
      const guide = await api.extCheckup(folder);
      const text = t("스킬·에이전트를 점검해 주세요.");
      // i18n-ok: 엔진에 넘기는 생각할 시간 값
      await api.send({ id, text, service: ui.prefs.service ?? "Claude Code", model: ui.prefs.model ?? null, model_label: await modelLabel(), effort: ui.prefs.effort ?? "자동", files: [], guide, readonly: true });
      ui.open(id);
    });
  }
</script>

<svelte:window onfocus={onFocusPrereq} />

<!-- 사용량 막대 묶음(서비스·더한 계정이 함께 쓴다, 이슈 252) -->
{#snippet keyGuide(g: NonNullable<LinkCard["guide"]>)}
  <ol class="kg">{#each g.steps as s}<li>{t(s)}</li>{/each}</ol>
  <button class="btn" type="button" onclick={() => api.openUrl(g.url).catch((e) => ui.say(errText(e), true))}><Icon name="globe" />{t(g.open)}</button>
{/snippet}

{#snippet meters(lim: Limits | undefined, rd: Readiness | "checking" | undefined, name: string)}
  <div class="card">
    {#each lim?.windows ?? [] as w (w.name)}
      <div class="r">
        <div class="txt"><div class="name">{windowName(w.name)}</div>{#if w.resets_at}<div class="sub">{left(w.resets_at)}</div>{/if}</div>
        <div class="meter">
          <div class="bar" role="meter" aria-label={t("{service} {window} 사용", { service: name, window: windowName(w.name) })} aria-valuenow={Math.round(w.used)} aria-valuemin="0" aria-valuemax="100">
            <i style="width:{Math.min(100, w.used)}%" class:warn={w.used >= 80}></i>
          </div>
          <b>{Math.round(w.used)}%</b>
        </div>
      </div>
    {:else}
      <div class="empty">{rd === "ready" ? t("'지금 확인'은 가장 작은 모델로 짧은 요청을 한 번 보내 확인해요.") : t("이 서비스를 쓸 수 있게 되면 여기에 사용량이 보여요.")}</div>
    {/each}
  </div>
{/snippet}

<div class="settings">
  <section class="body">
    <header class="top">
      <h2>{title}</h2>
      <p>{LEAD[ui.settingsPage] ? t(LEAD[ui.settingsPage]) : ""}</p>
    </header>

    {#if ui.policy && ["general", "links", "control", "extensions"].includes(ui.settingsPage)}
      <div class="notice" role="note">
        <b>{t("관리자 정책이 적용돼 있어요.")}</b>
        {#if ui.policy.message}{ui.policy.message}{:else}{t("회사·학교 관리자가 일부 설정을 잠갔어요.")}{/if}
        {t("잠긴 설정은 바꿀 수 없어요.")}
      </div>
    {/if}
    {#if ui.settingsPage === "general"}
      <div class="sec" id="ai-services">
        <div class="st"><h3>{t("AI 서비스")}</h3><p>{t("Calcifer 는 이 컴퓨터에 설치한 AI 프로그램으로 일해요.")}</p></div>
        <button class="btn" type="button" onclick={recheck}><Icon name="refresh" />{t("다시 확인")}</button>
      </div>
      <div class="card">
        {#each ui.services as sv (sv.id)}
          {@const st = READY[ready[sv.id] ?? "checking"]}
          <div class="r">
            <ServiceIcon kind={svcKey(sv.id)} size={32} />
            <div class="txt">
              <div class="name">{sv.name}{#if sv.id === (ui.prefs.service ?? "Claude Code")}<span class="cur">{t("(지금 쓰는 서비스)")}</span>{/if}<span class="pill {st[1]}">{#if st[1] === "ok"}<Icon name="check" size={12} />{/if}{t(st[0])}</span></div>
              {#if ready[sv.id] === "missing" || ready[sv.id] === "logged_out"}
                <ServiceSetup service={sv.id} ready={ready[sv.id]} recheck={false} onready={(r) => { ready[sv.id] = r; loadWho(sv.id, sv.id, null, r); }} />
              {:else}
                <div class="sub">{ready[sv.id] === "ready" ? t("로그인돼 있어요.") : t("확인 중이에요.")}</div>
              {/if}
            </div>
          </div>
        {:else}
          <div class="empty">{t("AI 서비스 목록을 불러오지 못했어요. '다시 확인'을 눌러 주세요.")}</div>
        {/each}
      </div>

      {#if accServices.length}
        <div class="sec"><div class="st"><h3>{t("계정")}</h3><p>{t("기본 계정은 이 컴퓨터에 로그인해 둔 계정이에요. 회사·개인 계정을 더 두고 입력창에서 골라 쓸 수 있어요.")}</p></div></div>
        <div class="card">
          <!-- 이 컴퓨터에 로그인해 둔 기본 계정(이슈 324). 이름을 읽을 수 없는 서비스는 풀어 쓴 말로 -->
          {#each baseServices as sv (sv.id)}
            {@const rd = ready[sv.id] ?? "checking"}
            {@const st = READY[rd]}
            {@const w = rd === "logged_out" ? null : who[sv.id]}
            <div class="r wrap">
              <ServiceIcon kind={svcKey(sv.id)} size={24} />
              <div class="txt">
                <div class="name">
                  {#if w?.name}<span class="who">{w.name}</span>{:else if rd === "ready"}{t("이 컴퓨터에 로그인한 계정")}{:else}{t("기본 계정")}{/if}<span class="cur">({sv.name})</span>
                  {#if w?.name || rd === "ready"}<span class="pill plain" title={t("위 'AI 서비스'에서 로그인한 계정이에요. 여기서는 이름을 바꾸거나 지울 수 없어요.")}>{t("기본 계정")}</span>{/if}
                  <span class="pill {st[1]}">{#if st[1] === "ok"}<Icon name="check" size={12} />{/if}{t(st[0])}</span>
                </div>
                <div class="sub">
                  {#if rd === "logged_out"}{t("아직 로그인하지 않았어요. 위 'AI 서비스'에서 로그인해 주세요.")}
                  {:else if rd === "unknown"}{t("로그인 상태를 확인하지 못했어요. 위에서 '다시 확인'을 눌러 주세요.")}
                  {:else if rd === "ready" && w?.plan}{t("{plan} 요금제", { plan: planName(w.plan) })}
                  {:else if rd === "ready" && w === null}{t("계정 이름은 이 서비스가 알려 주지 않아요.")}{/if}
                </div>
              </div>
            </div>
          {/each}
          {#each ui.accounts as a (a.id)}
            {@const st = READY[accReady[a.id] ?? "checking"]}
            <div class="r wrap">
              <ServiceIcon kind={svcKey(a.service)} size={24} />
              <div class="txt">
                {#if renaming === a.id}
                  <form class="keyrow" onsubmit={(e) => { e.preventDefault(); saveRename(a); }}>
                    <!-- svelte-ignore a11y_autofocus -->
                    <input aria-label={t("새 계정 이름")} maxlength="30" bind:value={renameText} autofocus onkeydown={(e) => { if (e.key === "Escape") { e.stopPropagation(); renaming = null; } }} />
                    <button class="btn" type="submit" disabled={!renameText.trim()}>{t("저장")}</button>
                    <button class="btn ghost" type="button" onclick={() => (renaming = null)}>{t("취소")}</button>
                  </form>
                {:else}
                  <div class="name">{a.name}<span class="cur">({svcName(a.service)})</span><span class="pill {st[1]}">{#if st[1] === "ok"}<Icon name="check" size={12} />{/if}{t(st[0])}</span></div>
                {/if}
                {#if accReady[a.id] === "logged_out"}
                  <ServiceSetup service={a.service} account={a.id} ready={accReady[a.id]} recheck={false} onready={(r) => { accReady[a.id] = r; loadWho(a.id, a.service, a.id, r); }} />
                {:else if accReady[a.id] === "missing"}
                  <div class="sub">{t("먼저 위에서 {service} 를 설치해 주세요.", { service: svcName(a.service) })}</div>
                {:else if accReady[a.id] === "ready"}
                  <div class="sub">{#if who[a.id]?.name}<span class="who">{who[a.id]?.name}</span>{:else}{t("로그인돼 있어요.")}{/if}</div>
                {/if}
              </div>
              {#if renaming !== a.id}
                <div class="acts">
                  <button class="ib" type="button" aria-label={t("{name} 이름 바꾸기", { name: a.name })} title={t("이름 바꾸기")} onclick={() => { renaming = a.id; renameText = a.name; }}><Icon name="edit" /></button>
                  <button class="ib danger" type="button" aria-label={t("{name} 지우기", { name: a.name })} title={t("지우기")} onclick={() => removeAccount(a)}><Icon name="trash" /></button>
                </div>
              {/if}
            </div>
          {:else}
            <div class="empty">{t("아직 추가한 계정이 없어요.")}</div>
          {/each}
          <form class="r wrap" onsubmit={(e) => { e.preventDefault(); addAccount(); }}>
            <div class="txt"><div class="name">{t("계정 추가")}</div><div class="sub">{t("이름을 붙여 추가한 뒤 로그인해요. 기본 폴더의 스킬·에이전트·지침은 함께 써요.")}</div></div>
            <div class="keyrow">
              {#if accServices.length > 1}
                <select aria-label={t("계정을 추가할 서비스")} bind:value={addService}>
                  {#each accServices as sv (sv.id)}<option value={sv.id}>{sv.name}</option>{/each}
                </select>
              {/if}
              <input aria-label={t("계정 이름")} placeholder={t("예: 회사, 개인")} maxlength="30" bind:value={addName} />
              <button class="btn" type="submit" disabled={!addName.trim()}><Icon name="plus" />{t("추가")}</button>
            </div>
          </form>
        </div>
      {/if}

      <div class="sec"><div class="st"><h3>{t("새 요청의 기본값")}</h3><p>{t("입력창 아래에서 바꾸면 여기도 같이 바뀌어요.")}</p></div></div>
      <div class="card">
        <div class="r">
          <div class="txt"><div class="name">{t("AI 서비스")}</div></div>
          <select aria-label={t("기본 AI 서비스")} value={ui.prefs.service ?? "Claude Code"}
            onchange={(e) => { ui.setPref("service", e.currentTarget.value as ServiceId); ui.setPref("model", null); }}>
            {#each ui.services as sv}<option value={sv.id}>{sv.name}</option>{/each}
          </select>
        </div>
        <div class="r">
          <div class="txt"><div class="name">{t("모델")}</div></div>
          <select aria-label={t("기본 모델")} value={ui.prefs.model ?? ""} onchange={(e) => ui.setPref("model", e.currentTarget.value || null)}>
            {#each models as m}<option value={m.value ?? ""}>{m.value === null ? t("기본 모델") : m.label}</option>{/each}
          </select>
        </div>
        <div class="r">
          <div class="txt"><div class="name">{t("생각할 시간")}</div><div class="sub">{t("길수록 답이 꼼꼼하지만 느리고 사용량이 늘어요.")}</div></div>
          <!-- i18n-ok: 엔진에 넘기는 생각할 시간 값(보일 때는 t) -->
          <select aria-label={t("기본 생각할 시간")} value={ui.prefs.effort ?? "자동"} onchange={(e) => ui.setPref("effort", e.currentTarget.value)}>
            {#each ui.efforts as f}<option value={f}>{t(f)}</option>{/each}
          </select>
        </div>
      </div>

      <div class="sec"><div class="st"><h3>{t("확인 방식")}</h3></div></div>
      <div class="card" id="confirm-mode">
        <div class="r">
          <div class="txt">
            <div class="name">{t("파일을 바꾸기 전에")}</div>
            <!-- 고르기 전에 무엇이 되는지 보여 준다(이슈 149) -->
            <div class="sub" id="confirm-desc">
              <div class:picked={mode === "careful"}><b>{t("꼼꼼히")}</b>{t(": 바꾸기 전에 계획을 보여 드리고, '변경 시작'을 누르면 바꿔요.")}</div>
              <div class:picked={mode === "trust"}><b>{t("믿고 맡기기")}</b>{t(": 계획 확인 없이 바로 바꿔요. 파일 지우기, 명령 실행, 밖으로 보내는 일, 되돌릴 수 없는 변경은 먼저 물어요. 잘못 바뀐 것은 변경 카드에서 되돌릴 수 있어요(최근 5개까지).")}</div>
              <div>{t("Codex 를 쓰면 AI 가 명령을 실행해도 하나씩 묻지 못해요. 대신 폴더 밖 파일 바꾸기와 인터넷은 막아요.")}</div>
              <div><More text={t("되돌리기는 다른 대화가 같은 폴더를 바꾸기 전까지 돼요. 연결한 도구를 '그냥 쓰기'로 두면 그 도구는 묻지 않아요.")} /></div>
            </div>
          </div>
          <div class="seg" role="radiogroup" aria-label={t("확인 방식")} aria-describedby="confirm-desc">
            {#each [["careful", t("꼼꼼히")], ["trust", t("믿고 맡기기")]] as [v, l]}
              <button type="button" role="radio" aria-checked={mode === v} class:on={mode === v}
                onclick={() => ui.setPref("confirm", v as "careful" | "trust")}>{l}</button>
            {/each}
          </div>
        </div>
        <div class="r" id="check-ai">
          <div class="txt">
            <div class="name">{t("다 만든 뒤 안전 점검")}</div>
            <div class="sub" id="check-ai-desc">
              {#if checkLocked}
                {#if nextOthers.length}
                  <div>{t("다른 AI 를 연결하면 고를 수 있어요.")} <button class="link in" type="button" onclick={toServices}>{t("연결하기")}</button></div>
                {:else}
                  <div>{t("관리자 정책으로 다른 AI 를 쓸 수 없어요.")}</div>
                {/if}
              {:else if checkAi && (!checkInfo || checkInfo.unasked === false)}
                <div>{t("관리자 정책으로 {ai} 를 쓸 수 없어서 지금은 만든 AI 가 점검해요.", { ai: checkAi })}</div>
              {:else if checkAi && offAi(checkAi)}
                <div>{t("{ai} 연결이 끊겨서 지금은 만든 AI 가 점검해요.", { ai: checkAi })} <button class="link in" type="button" onclick={toServices}>{t("연결하기")}</button></div>
              {:else if checkAi && checkInfo?.direct === false}
                <div>{t("{ai} 를 따로 정한 주소로 쓰고 있어서 지금은 만든 AI 가 점검해요.", { ai: checkAi })}</div>
              {:else}
                {#if checkAi && checkAi === mainAi}<div>{t("지금 쓰는 AI 와 같아서, 다른 AI 로 만들 때만 {ai} 가 따로 점검해요.", { ai: checkAi })}</div>
                {:else}<div>{checkAi ? t("만든 AI 가 놓친 것까지 {ai} 가 한 번 더 살펴봐요. 의견이 다르면 둘 다 보여 드려요.", { ai: checkAi }) : t("다른 AI 를 고르면 만든 AI 가 놓친 것까지 한 번 더 살펴봐요.")}</div>{/if}
                <div>{checkAi
                  ? t("점검할 때마다 대화, 첨부, 폴더의 파일을 {company} 로 보내고, {ai} 사용량을 써요. 파일은 바꾸지 않아요.", { ai: checkAi, company: checkInfo?.company ?? checkAi })
                  : t("점검할 때마다 대화, 첨부, 폴더의 파일을 그 AI 회사로 보내고, 그 AI 의 사용량을 써요.")}</div>
                {#if !checkAi || checkAi === "Codex"}<div>{t("Codex 는 폴더 밖 파일도 읽을 수 있어요.")}</div>{/if}
                <div><More text={t("수정할 것이 나오면 만든 AI 에게도 물어봐서 시간과 사용량이 더 들어요. 기록에 남기지 않는 대화, 메신저로 맡긴 일, 나눠 맡긴 일은 만든 AI 가 점검해요. 예약한 일은 고른 AI 가 점검해요.")} /></div>
              {/if}
            </div>
          </div>
          <select aria-label={t("다 만든 뒤 안전 점검")} aria-describedby="check-ai-desc" disabled={checkLocked} value={checkAi ?? ""}
            onchange={(e) => ui.setPref("check_ai", (e.currentTarget.value || null) as ServiceId | null)}>
            <option value="">{t("만든 AI 가 점검")}</option>
            {#each ui.services as sv (sv.id)}
              <option value={sv.id} disabled={offAi(sv.id) && sv.id !== checkAi}>{offAi(sv.id) ? t("{ai} 가 점검 (연결 안 됨)", { ai: sv.name }) : t("{ai} 가 점검", { ai: sv.name })}</option>
            {/each}
            {#if checkAi && !checkInfo}<option value={checkAi}>{t("{ai} 가 점검", { ai: checkAi })}</option>{/if}
          </select>
        </div>
      </div>

      <div class="sec"><div class="st"><h3>{t("사용량을 다 쓰면")}</h3></div></div>
      <div class="card" id="limit-next">
        <div class="r">
          <div class="txt">
            <div class="name">{t("하던 일 이어 하기")}</div>
            <div class="sub" id="limit-next-desc">
              {#if nextLocked}
                {#if nextOthers.length}
                  <div>{t("다른 AI 를 연결하면 고를 수 있어요.")} <button class="link in" type="button" onclick={toServices}>{t("연결하기")}</button></div>
                {:else}
                  <div>{t("관리자 정책으로 다른 AI 를 쓸 수 없어요.")}</div>
                {/if}
              {:else if nextAi && (!nextInfo || nextInfo.unasked === false)}
                <div>{t("관리자 정책으로 {ai} 를 쓸 수 없어서 지금은 넘기지 않고 물어봐요.", { ai: nextAi })}</div>
              {:else if nextAi && offAi(nextAi)}
                <div>{t("{ai} 연결이 끊겨서 지금은 넘기지 않고 물어봐요.", { ai: nextAi })} <button class="link in" type="button" onclick={toServices}>{t("연결하기")}</button></div>
              {:else}
                {#if nextAi === mainAi}<div>{t("지금 쓰는 AI 와 같아서, {ai} 가 멈추면 넘길 곳이 없어요.", { ai: nextAi })}</div>{/if}
                {@const never = !!nextAi && nextAi !== mainAi && mainAi === "Gemini CLI"}
                {#if never}<div>{t("지금 쓰는 Gemini CLI 는 언제 풀리는지 알려 주지 않아서, 멈추면 넘기지 않고 물어봐요.")}</div>{/if}
                <div>{nextAi && never
                  ? t("다른 AI 를 쓰다 멈추면 묻지 않고 {ai} 로 넘겨요. 대화, 첨부, 폴더의 파일을 {company} 로 보내고, {ai} 사용량을 써요.", { ai: nextAi, company: nextInfo?.company ?? nextAi })
                  : nextAi
                  ? t("묻지 않고 {ai} 로 넘겨요. 대화, 첨부, 폴더의 파일을 {company} 로 보내고, {ai} 사용량을 써요.", { ai: nextAi, company: nextInfo?.company ?? nextAi })
                  : t("AI 를 골라 두면 묻지 않고 넘겨요. 대화, 첨부, 폴더의 파일을 그 AI 회사로 보내고, 그 AI 의 사용량을 써요.")}</div>
                {#if nextAi === "Codex"}<div>{t("Codex 는 폴더 밖 파일도 읽을 수 있어요.")}</div>{/if}
                <div>{t("넘겨받은 AI 는 '믿고 맡기기'여도 파일을 바꾸기 전에 계획을 보여 드리고 확인을 받아요.")}</div>
              {/if}
            </div>
          </div>
          <select aria-label={t("사용량을 다 쓰면")} aria-describedby="limit-next-desc" disabled={nextLocked} value={nextAi ?? ""}
            onchange={(e) => ui.setPref("auto_handoff", (e.currentTarget.value || null) as ServiceId | null)}>
            <option value="">{t("물어보기")}</option>
            {#each ui.services as sv (sv.id)}
              <option value={sv.id} disabled={offAi(sv.id) && sv.id !== nextAi}>{offAi(sv.id) ? t("{ai} 로 넘기기 (연결 안 됨)", { ai: sv.name }) : t("{ai} 로 넘기기", { ai: sv.name })}</option>
            {/each}
            {#if nextAi && !nextInfo}<option value={nextAi}>{t("{ai} 로 넘기기", { ai: nextAi })}</option>{/if}
          </select>
        </div>
      </div>

      <div class="sec"><div class="st"><h3>{t("알림")}</h3></div></div>
      <div class="card">
        <div class="r">
          <div class="txt">
            <div class="name">{t("답이 끝나면 알림")}</div>
            <div class="sub">{t("Calcifer 창을 보고 있지 않을 때 답이 오거나 실패하면 컴퓨터 알림으로 알려 드려요.")}</div>
          </div>
          <Switch label={t("답이 끝나면 알림")} checked={ui.prefs.notify_done ?? true} onchange={(v) => ui.setPref("notify_done", v)} />
        </div>
        <div class="r">
          <div class="txt">
            <div class="name">{t("확인이 필요하면 알림")}</div>
            <div class="sub">{t("'변경 시작'을 눌러 주셔야 AI 가 이어서 일해요. 그때 알려 드려요.")}</div>
          </div>
          <Switch label={t("확인이 필요하면 알림")} checked={ui.prefs.notify_ask ?? true} onchange={(v) => ui.setPref("notify_ask", v)} />
        </div>
        <div class="r">
          <div class="txt">
            <div class="name">{t("알림에 대화 이름 보이기")}</div>
            <div class="sub"><More text={t("대화 이름은 처음 보낸 요청 글이라 잠금 화면에도 보일 수 있어요. 끄면 'Calcifer'로만 알려 드려요.")} /></div>
          </div>
          <Switch label={t("알림에 대화 이름 보이기")} checked={ui.prefs.notify_name ?? true} onchange={(v) => ui.setPref("notify_name", v)} />
        </div>
        <div class="r">
          <div class="txt">
            <div class="name">{t("알림이 오는지 보기")}</div>
            <div class="sub">{t("알림이 안 오면 시스템 설정의 알림에서 Calcifer 를 허용해 주세요. 알림을 누르면 그 대화가 열려요.")}</div>
          </div>
          <button class="btn" type="button" onclick={() => act(() => api.notifyTest(), t("시험 알림을 보냈어요."))}>{t("시험 알림 보내기")}</button>
        </div>
      </div>

      <div class="sec"><div class="st"><h3>{t("다른 앱의 대화")}</h3></div></div>
      <div class="card">
        <div class="r">
          <div class="txt">
            <div class="name">{t("Claude 데스크톱 앱 대화 보이기")}</div>
            <div class="sub"><More text={t("Claude 데스크톱 앱(Code)에서 쓰던 대화를 왼쪽 목록에 '데스크톱 앱' 표시와 함께 복사해 보여요. 여기서 보내면 복사본으로 이어 가고, 데스크톱 앱의 대화는 바꾸지 않아요. 끄면 아직 보내지 않은 복사본은 목록에서 빠져요.")} /></div>
          </div>
          <Switch label={t("Claude 데스크톱 앱 대화 보이기")} checked={ui.prefs.desktop_sessions ?? true}
            onchange={(v) => void ui.setPref("desktop_sessions", v).then(() => ui.syncDesktop(true))} />
        </div>
      </div>

      <div class="sec"><div class="st"><h3>{t("창을 닫을 때")}</h3><p>{t("오래 걸리는 일을 맡기고 창을 닫아도 멈추지 않게 해요.")}</p></div></div>
      <div class="card">
        <div class="r wrap">
          <span class="ibox"><Icon name="window" size={18} /></span>
          <div class="txt"><div class="name">{t("창을 닫으면")}</div><div class="sub">{CLOSE_SUB[ui.prefs.close_mode ?? "auto"]}</div></div>
          <div class="seg" role="radiogroup" aria-label={t("창을 닫으면")}>
            {#each [["auto", t("일할 때만 남기")], ["tray", t("늘 남기")], ["quit", t("바로 끝내기")]] as [v, l]}
              <button type="button" role="radio" aria-checked={(ui.prefs.close_mode ?? "auto") === v} class:on={(ui.prefs.close_mode ?? "auto") === v}
                onclick={() => ui.setPref("close_mode", v as "auto" | "tray" | "quit")}>{l}</button>
            {/each}
          </div>
        </div>
        <div class="r">
          <span class="ibox"><Icon name="moon" size={18} /></span>
          <div class="txt">
            <div class="name">{t("일하는 동안 잠들지 않기")}</div>
            <div class="sub"><More text={t("AI 가 일하는 동안 컴퓨터가 잠자기에 들어가지 않게 해요. 화면은 꺼져도 돼요. 노트북 덮개를 닫으면 잠드니 열어 두세요.")} /></div>
          </div>
          <Switch label={t("일하는 동안 잠들지 않기")} checked={ui.prefs.keep_awake ?? true} onchange={(v) => ui.setPref("keep_awake", v)} />
        </div>
        <div class="r">
          <span class="ibox"><Icon name="keyboard" size={18} /></span>
          <div class="txt">
            <div class="name">{t("어디서나 Calcifer 부르기")}</div>
            <div class="sub"><More text={t("다른 앱을 쓰다가도 {key} 를 누르면 Calcifer 가 앞으로 와서 입력창에 바로 적을 수 있어요. 다른 앱이 같은 단축키를 쓰면 켜지지 않아요.", { key: isMac ? "⌘ Shift Space" : "Ctrl+Shift+Space" })} /></div>
          </div>
          <Switch label={t("어디서나 Calcifer 부르기")} checked={ui.prefs.quick_key ?? false} onchange={(v) => ui.setPref("quick_key", v)} />
        </div>
      </div>

    {:else if ui.settingsPage === "control"}
      <div class="sec"><div class="st"><h3>{t("웹 검색")}</h3></div></div>
      <div class="card" id="web-search">
        <div class="r">
          <div class="txt">
            <div class="name">{t("질문에 답할 때 웹에서 찾아보기")}</div>
            <div class="sub">{t("최신 정보가 필요하면 AI 가 웹을 검색하고 답 끝에 출처 링크를 달아요. 검색어는 검색 서비스로 보내지고 작업 내역에 보여요. 파일을 바꾸는 단계에서는 찾지 않아요.")}</div>
          </div>
          <Switch label={t("질문에 답할 때 웹에서 찾아보기")} checked={ui.prefs.web ?? true} disabled={ui.policy?.web != null} onchange={(v) => ui.setPref("web", v)} />
        </div>
      </div>

      <div class="sec"><div class="st"><h3>{t("웹사이트 대신 조작")}</h3></div></div>
      <div class="card" id="browse">
        <div class="r">
          <div class="txt">
            <div class="name">{t("허용한 사이트에서 AI 가 대신 눌러 보기")}</div>
            <div class="sub"><More text={t("여기 추가한 사이트만 AI 가 새 브라우저 창으로 열어 읽어요. 누르기·입력은 계획을 확인해 주신 뒤에만 해요. 평소 쓰는 브라우저의 로그인은 쓰지 않아요.")} /></div>
          </div>
        </div>
        {#if prereq}
          <div class="r prep">
            <div class="txt">
              {#if prereq.chrome && prereq.node_major >= 18}
                <div class="sub">{t("필요한 프로그램(Chrome·Node.js)이 모두 있어요.")}</div>
              {:else}
                <div class="sub">{prereq.chrome ? t("Chrome 이 있어요.") : t("Chrome 이 필요해요.")}</div>
                {#if !prereq.chrome}<div class="prep-acts"><button class="btn" type="button" onclick={() => api.openUrl("https://www.google.com/chrome/").catch((e) => ui.say(errText(e), true))}>{t("Chrome 내려받기 페이지")}</button></div>{/if}
                <NodeSetup need={18} status={prereq} onrecheck={loadPrereq} recheck={false} />
                <div class="prep-acts"><button class="btn" type="button" onclick={loadPrereq}>{t("다시 확인")}</button></div>
              {/if}
            </div>
          </div>
        {/if}
        <form class="r add" onsubmit={(e) => { e.preventDefault(); addSite(); }}>
          <input bind:value={siteText} placeholder={t("예: naver.com")} aria-label={t("허용할 사이트")} maxlength="200" spellcheck="false" />
          <button class="btn" type="submit" disabled={!siteText.trim()}><Icon name="plus" />{t("허용")}</button>
        </form>
        {#each browseSites as site (site)}
          <div class="r">
            <span class="grow site">{site}</span>
            <button class="btn ghost" type="button" aria-label={t("{site} 허용 해제", { site })} onclick={() => ui.setPref("browse_sites", browseSites.filter((x) => x !== site))}>{t("해제")}</button>
          </div>
        {/each}
      </div>

      <div class="sec"><div class="st"><h3>{t("컴퓨터 앱 대신 조작")}</h3></div></div>
      <div class="card" id="desktop">
        <div class="r">
          <div class="txt">
            <div class="name">{t("허용한 앱에서 AI 가 대신 눌러 보기")}</div>
            {#if appsOk !== false}
              <div class="sub"><More text={t("여기 고른 앱만 AI 가 창의 글과 버튼을 읽어요. 누르기·입력은 계획을 확인해 주신 뒤에만 해요. 메일·메신저처럼 민감한 앱은 '읽기도 확인 받기'를 켜면 창을 읽는 것도 확인 뒤에만 해요. 처음 쓸 때 시스템 설정 › 개인정보 보호 및 보안 › 손쉬운 사용에서 Calcifer Desktop 을 켜 주셔야 해요. 이 권한은 앱 조작 도우미에만 붙어서, 다른 도구 연결이 직접 쓰지는 못해요. 터미널·개발 도구·브라우저·암호 관리 앱처럼 다른 경계를 넘을 수 있는 앱은 목록에 나오지 않아요.")} /></div>
            {:else}
              <div class="sub">{t("지금은 맥에서만 쓸 수 있어요.")}</div>
            {/if}
          </div>
        </div>
        {#if appsOk}
          {#if !picking}
            <div class="r">
              <button class="btn" type="button" onclick={openPicker}><Icon name="plus" />{t("설치된 앱에서 고르기")}</button>
            </div>
          {:else}
            <div class="r add">
              <input bind:value={appQuery} placeholder={t("앱 이름으로 찾기")} aria-label={t("허용할 앱 찾기")} maxlength="60" spellcheck="false" />
              <button class="btn ghost" type="button" onclick={() => (picking = false)}>{t("닫기")}</button>
            </div>
            <ul class="picks" aria-label={t("설치된 앱")}>
              {#if installed === null}
                <li class="hint">{t("설치된 앱을 읽는 중이에요.")}</li>
              {:else if !choices.length}
                <li class="hint">{appQuery.trim() ? t("찾는 앱이 없어요.") : t("고를 수 있는 앱이 없어요.")}</li>
              {/if}
              {#each choices as a (a.bundle)}
                <li>
                  <span class="grow"><span class="site">{a.name}</span><small class="bundle">{a.bundle}</small></span>
                  <button class="btn" type="button" aria-label={t("{app} 허용", { app: a.name })} onclick={() => addApp(a)}>{t("허용")}</button>
                </li>
              {/each}
            </ul>
          {/if}
          {#each desktopApps as app (app.bundle)}
            <div class="r">
              <span class="grow"><span class="site">{app.name}</span><small class="bundle">{app.bundle}</small></span>
              <span class="ask" title={t("켜면 메일·메신저처럼 민감한 앱의 창도 계획을 확인해 주신 뒤에만 읽어요.")}>
                <span class="ask-l">{t("읽기도 확인 받기")}</span>
                <Switch label={t("{app} 창 읽기도 확인 받기", { app: app.name })} checked={!!app.read_ask} onchange={(on) => setReadAsk(app, on)} />
              </span>
              <button class="btn ghost" type="button" aria-label={t("{app} 허용 해제", { app: app.name })} onclick={() => ui.setPref("desktop_apps", desktopApps.filter((x) => x.bundle !== app.bundle))}>{t("해제")}</button>
            </div>
          {/each}
        {/if}
      </div>

    {:else if ui.settingsPage === "remote"}
      <div class="sec"><div class="st"><h3>{t("휴대폰에서 보기")}</h3><p>{t("같은 공유기(와이파이)에 연결된 휴대폰에서 대화 목록과 답을 보고, 변경 계획에 답해요. 지울 파일, 명령 실행, 연결한 도구로 할 일은 컴퓨터에서만 허용할 수 있어요.")}</p></div></div>
      <div class="card" id="phone">
        <div class="r">
          <div class="txt">
            <div class="name">{remote?.on ? t("켜져 있어요") : t("꺼져 있어요")}</div>
            <div class="sub">{t("모르는 사람과 함께 쓰는 와이파이에서는 켜지 마세요. 오가는 내용을 누가 엿볼 수 있어요. 앱을 끄거나 컴퓨터가 잠들면 휴대폰에서 볼 수 없어요.")}</div>
          </div>
          {#if remote?.on}
            <button class="btn ghost" type="button" disabled={remoteBusy} onclick={() => remoteDo(api.remoteStop)}>{t("끄기")}</button>
          {:else}
            <button class="btn" type="button" disabled={remoteBusy} onclick={() => remoteDo(api.remoteStart)}>{remoteBusy ? t("켜는 중") : t("켜기")}</button>
          {/if}
        </div>
        {#if remote?.on}
          {#if remote.pair}
            {@const pair = remote.pair}
            <div class="r qr">
              <svg viewBox="-4 -4 {pair.size + 8} {pair.size + 8}" role="img" aria-label={t("휴대폰을 묶는 QR 코드")} shape-rendering="crispEdges"><path d={pair.path} /></svg>
              <div class="txt">
                <div class="name">{t("휴대폰 카메라로 찍어 주세요")}</div>
                <div class="sub">{t("코드는 {n}분 안에 한 번만 쓸 수 있어요.", { n: Math.max(1, Math.ceil(pair.left / 60)) })}</div>
              </div>
              <span class="qb"><button class="btn ghost" type="button" onclick={() => copyText(pair.url, t("주소를 복사했어요. 내 휴대폰의 Safari 나 Chrome 에 붙여 넣어 주세요."))}>{t("주소 복사")}</button><button class="btn ghost" type="button" disabled={remoteBusy} onclick={() => remoteDo(() => api.remoteCode(false))}>{t("닫기")}</button></span>
            </div>
            <div class="r">
              <details class="txt help">
                <summary>{t("휴대폰에서 안 열리나요?")}</summary>
                <ol>
                  <li>{t("휴대폰을 이 컴퓨터와 같은 와이파이에 연결해 주세요. 손님용 와이파이에서는 열리지 않아요.")}</li>
                  <li>{isMac ? t("시스템 설정, 네트워크, 방화벽의 옵션에서 Calcifer 를 '들어오는 연결 허용'으로 바꿔 주세요.") : t("Windows 방화벽이 물으면 Calcifer 의 '개인 네트워크' 연결을 허용해 주세요.")}</li>
                  <li>{t("VPN 을 쓰고 있으면 잠시 꺼 주세요.")}</li>
                </ol>
              </details>
            </div>
          {:else}
            <div class="r">
              <div class="txt">
                <div class="name">{remote.url ? t("묶은 휴대폰에서 여는 주소") : t("네트워크에 연결돼 있지 않아요")}</div>
                {#if remote.url}<code class="site">{remote.url}</code>{/if}
              </div>
              <button class="btn" type="button" disabled={remoteBusy || !remote.url} onclick={() => remoteDo(() => api.remoteCode(true))}>{t("휴대폰 추가")}</button>
            </div>
          {/if}
        {/if}
        {#each remote?.phones ?? [] as p (p.id)}
          <div class="r">
            <div class="txt">
              <div class="name">{phoneName(p)}</div>
              {#if p.moved}
                <div class="sub warn">{t("컴퓨터 주소가 바뀌었어요. 이 휴대폰을 다시 추가해 주세요.")}</div>
              {:else}
                <div class="sub">{t("마지막 접속: {when}", { when: ago(p.seen, now) })}</div>
              {/if}
            </div>
            <button class="btn ghost" type="button" disabled={remoteBusy} aria-label={t("{name} 끊기", { name: phoneName(p) })} onclick={() => remoteDo(() => api.remoteForget(p.id))}>{t("끊기")}</button>
          </div>
        {/each}
      </div>

      <div class="sec"><div class="st"><h3>{t("메신저로 일 맡기기")}</h3><p>{t("밖에서 텔레그램으로 일을 맡기고 답을 받아요. 맡긴 일은 정해 둔 폴더에서 읽기만 하고 파일은 바꾸지 않아요. 맡긴 글과 답은 텔레그램 서버를 거쳐 가요.")}</p></div></div>
      <div class="card" id="messenger">
        {#if !msgr?.connected}
          <div class="r">
            <div class="txt">
              <div class="name">{t("텔레그램 봇 연결")}</div>
              <div class="sub">{t("텔레그램에서 @BotFather 에게 /newbot 을 보내 나만 쓸 봇을 만들고, 받은 토큰을 붙여 넣어 주세요. 토큰은 이 컴퓨터에만 저장해요.")}</div>
            </div>
          </div>
          <form class="r add" onsubmit={(e) => { e.preventDefault(); msgrConnect(); }}>
            <input type="password" bind:value={botToken} placeholder={t("봇 토큰")} aria-label={t("텔레그램 봇 토큰")} maxlength="120" spellcheck="false" autocomplete="off" />
            <button class="btn" type="submit" disabled={!botToken.trim() || msgrBusy}>{msgrBusy ? t("확인 중") : t("연결하기")}</button>
          </form>
        {:else}
          <div class="r">
            <div class="txt">
              <div class="name">@{msgr.bot}</div>
              {#if msgr.problem}
                <div class="sub warn">{t("텔레그램에서 글을 받지 못하고 있어요: {why}", { why: msgr.problem })}</div>
              {/if}
              {#if msgr.paired}
                <div class="sub">{t("내 텔레그램과 묶였어요. 이 봇에게 보낸 내 글만 일이 돼요.")}</div>
              {:else if msgr.code}
                <div class="sub">{t("'텔레그램에서 열기'를 눌러 시작을 누르거나, 이 봇에게 아래 글을 보내 주세요. 보낸 사람만 묶여요({min}분 안에).", { min: Math.max(1, Math.ceil(msgr.code_left / 60)) })}</div>
                <code class="site">/start {msgr.code}</code>
              {:else}
                <div class="sub warn">{t("묶기 코드가 지났어요. 새 코드를 받아 주세요.")}</div>
              {/if}
            </div>
            {#if msgr.code}
              <button class="btn" type="button" onclick={() => msgr?.code && api.openUrl(`https://t.me/${msgr.bot}?start=${msgr.code}`).catch((e) => ui.say(errText(e), true))}>{t("텔레그램에서 열기")}</button>
              <button class="btn ghost" type="button" onclick={() => msgr?.code && copyText(`/start ${msgr.code}`, t("복사했어요. 텔레그램에서 봇에게 보내 주세요."))}>{t("복사")}</button>
            {:else}
              <button class="btn ghost" type="button" disabled={msgrBusy} onclick={() => msgrDo(api.messengerCode)}>{msgr.paired ? t("다시 묶기") : t("새 코드 받기")}</button>
            {/if}
          </div>
          <div class="r">
            <div class="txt">
              <div class="name">{t("일할 폴더")}</div>
              {#if msgr.folder}
                <div class="sub site">{msgr.folder}</div>
              {:else}
                <div class="sub warn">{t("아직 고르지 않았어요. 고르기 전에는 맡긴 일을 시작하지 않아요.")}</div>
              {/if}
            </div>
            <button class="btn" type="button" disabled={msgrBusy} onclick={msgrPick}>{t("폴더 고르기")}</button>
          </div>
          {#if msgr.paired}
            <div class="r">
              <div class="txt">
                <div class="name">{t("텔레그램으로 알림 받기")}</div>
                <div class="sub">{t("컴퓨터에서 하던 대화도 끝나거나 확인이 필요하면 알려요. 휴대폰이 잠겨 있어도 와요. 대화 이름이 텔레그램 서버를 거쳐 가요. 기록에 남기지 않는 대화는 알리지 않아요.")}</div>
              </div>
              <Switch label={t("텔레그램으로 알림 받기")} checked={msgr.alert} onchange={(on) => msgrDo(() => api.messengerAlert(on))} />
            </div>
          {/if}
          <div class="r">
            <div class="txt"><div class="sub">{t("끊으면 토큰과 묶인 텔레그램을 이 컴퓨터에서 지워요.")}</div></div>
            <button class="btn ghost" type="button" disabled={msgrBusy} onclick={() => msgrDo(api.messengerDisconnect)}>{t("연결 끊기")}</button>
          </div>
        {/if}
      </div>

    {:else if ui.settingsPage === "screen"}
      <div class="card">
        <div class="r">
          <span class="ibox"><Icon name="brush" size={18} /></span>
          <div class="txt"><div class="name">{t("테마")}</div><div class="sub">{t("밝게·어둡게 중 고르거나 컴퓨터 설정을 따라가요.")}</div></div>
          <div class="seg" role="radiogroup" aria-label={t("테마")}>
            {#each [["system", t("컴퓨터 설정")], ["light", t("밝게")], ["dark", t("어둡게")]] as [v, l]}
              <button type="button" role="radio" aria-checked={(ui.prefs.theme ?? "system") === v} class:on={(ui.prefs.theme ?? "system") === v}
                onclick={() => ui.setPref("theme", v as "system" | "light" | "dark")}>{l}</button>
            {/each}
          </div>
        </div>
        <div class="r">
          <span class="ibox"><Icon name="globe" size={18} /></span>
          <div class="txt"><div class="name">{t("언어")}</div><div class="sub">{t("화면에 쓰는 말을 골라요. 다시 켜지 않아도 바로 바뀌어요.")}</div></div>
          <div class="seg" role="radiogroup" aria-label={t("언어")}>
            {#each LANGS as [v, name]}
              <button type="button" role="radio" lang={v} aria-checked={lang() === v} class:on={lang() === v}
                onclick={() => ui.setPref("lang", v)}>{name}</button>
            {/each}
          </div>
        </div>
        <div class="r">
          <span class="ibox"><Icon name="brush" size={18} /></span>
          <div class="txt"><div class="name">{t("일하는 동안 불씨 친구 보이기")}</div><div class="sub"><More text={t("AI 가 답을 만드는 동안 진행 줄 앞에 작은 불씨 캐릭터가 나와요. 작업 중, 차례를 기다리는 중, 확인을 기다리는 중에 따라 모습이 달라요. 끄면 움직이지 않는 작은 아이콘으로 바뀌어요.")} /></div></div>
          <Switch label={t("일하는 동안 불씨 친구 보이기")} checked={ui.prefs.buddy ?? true} onchange={(v) => ui.setPref("buddy", v)} />
        </div>
        <div class="r">
          <span class="ibox"><Icon name="panel" size={18} /></span>
          <div class="txt"><div class="name">{t("파일 패널 열어 두기")}</div><div class="sub">{t("대화 오른쪽에 폴더의 파일과 바뀐 파일을 보여요. 창이 좁으면 저절로 접혀요.")}</div></div>
          <Switch label={t("파일 패널 열어 두기")} checked={ui.prefs.files_open ?? false} onchange={(v) => ui.setPref("files_open", v)} />
        </div>
      </div>

    {:else if ui.settingsPage === "usage"}
      <div class="card">
        <div class="r">
          <span class="ibox"><Icon name="refresh" size={18} /></span>
          <div class="txt">
            <div class="name">{t("사용량 저절로 새로 받기")}</div>
            <div class="sub"><More text={t("요청할 때마다 값이 바로 바뀌어요. 켜 두면 15분 넘게 요청이 없을 때 가장 작은 모델로 짧은 요청을 보내 새로 받아요(사용량을 아주 조금 써요).")} /></div>
          </div>
          <Switch label={t("사용량 저절로 새로 받기")} checked={ui.prefs.usage_auto ?? true} onchange={(v) => ui.setPref("usage_auto", v)} />
        </div>
      </div>
      {#each ui.services as sv (sv.id)}
        {@const lim = ui.limits.find((l) => l.service === svcKey(sv.id))}
        <div class="sec">
          <div class="st">
            <h3 class="withicon"><ServiceIcon kind={svcKey(sv.id)} size={22} />{sv.name}{#if ui.accountsOf(sv.id).length}<span class="cur">({t("기본 계정")})</span>{/if}</h3>
            <p>
              {#if who[sv.id]?.name && ui.accountsOf(sv.id).length}<span class="who mail">{who[sv.id]?.name}</span>{/if}
              {#if !hasLimits(sv.id)}{t("이 서비스는 요금제 사용량을 알려 주지 않아요.")}
              {:else if lim}{t("{ago}에 받은 값이에요.", { ago: ago(lim.at, Math.round(now)) })}
              {:else if ready[sv.id] === "missing"}{t("설치되어 있지 않아요.")}
              {:else if ready[sv.id] === "logged_out"}{t("로그인하면 사용량을 받을 수 있어요.")}
              {:else}{t("아직 확인하지 않았어요. 이 서비스로 요청하거나 '지금 확인'을 누르면 보여요.")}{/if}
            </p>
          </div>
          {#if hasLimits(sv.id)}
          <button class="btn" type="button" disabled={!!ui.refreshingUsage || ready[sv.id] !== "ready"} onclick={() => ui.refreshUsage(sv.id)}>
            <Icon name="refresh" />{ui.refreshingUsage === limitKey(sv.id) ? t("확인 중") : t("지금 확인")}
          </button>
          {/if}
        </div>
        {#if hasLimits(sv.id)}
          {@render meters(lim, ready[sv.id], sv.name)}
          <!-- 더한 계정마다 따로(이슈 252) -->
          {#each ui.accountsOf(sv.id) as a (a.id)}
            {@const key = limitKey(sv.id, a.id)}
            {@const alim = ui.limits.find((l) => l.service === key)}
            {@const label = t("{service} ({name})", { service: sv.name, name: a.name })}
            <div class="sec">
              <div class="st">
                <h4>{label}</h4>
                <p>
                  {#if who[a.id]?.name}<span class="who mail">{who[a.id]?.name}</span>{/if}
                  {#if alim}{t("{ago}에 받은 값이에요.", { ago: ago(alim.at, Math.round(now)) })}
                  {:else if accReady[a.id] === "logged_out"}{t("로그인하면 사용량을 받을 수 있어요.")}
                  {:else}{t("아직 확인하지 않았어요. 이 계정으로 요청하거나 '지금 확인'을 누르면 보여요.")}{/if}
                </p>
              </div>
              <button class="btn" type="button" disabled={!!ui.refreshingUsage || accReady[a.id] !== "ready"} onclick={() => ui.refreshUsage(sv.id, false, a.id)}>
                <Icon name="refresh" />{ui.refreshingUsage === key ? t("확인 중") : t("지금 확인")}
              </button>
            </div>
            {@render meters(alim, accReady[a.id], label)}
          {/each}
        {/if}
      {/each}

    {:else if ui.settingsPage === "memory"}
      {#if !memory}
        <div class="card"><div class="empty">{t("불러오는 중이에요.")}</div></div>
      {:else}
        {#if memory.notice}<div class="notice">{memory.notice}</div>{/if}
        <div class="card">
          <div class="r">
            <span class="ibox"><Icon name="memory" size={18} /></span>
            <div class="txt"><div class="name">{t("취향 기억하기")}</div><div class="sub"><More text={t("켜 두면 같은 폴더의 지난 대화 중 관련 있는 것도 찾아 참고해요. 끄면 기억한 것을 AI 에 보내지 않고 새로 기억하지도 않아요.")} /></div></div>
            <Switch label={t("취향 기억하기")} checked={memory.on} onchange={(v) => act(async () => { await api.memoryTurn(v); await loadMemory(); })} />
          </div>
        </div>
        <div class="sec">
          <div class="st"><h3>{t("기억한 취향")} <span class="count">{memory.items.length}</span></h3></div>
          {#if memory.items.length}
            <button class="btn ghost" type="button" onclick={async () => { if (await ui.ask(t("기억한 취향을 모두 지울까요? 되돌릴 수 없어요."), t("모두 지우기"), t("취소"), "danger")) act(async () => { await api.memoryClear(); await loadMemory(); }); }}>{t("모두 지우기")}</button>
          {/if}
        </div>
        <div class="card">
          <form class="r add" onsubmit={(e) => { e.preventDefault(); addMemory(); }}>
            <input bind:value={memText} placeholder={t("예: 답은 표보다 목록으로 짧게")} aria-label={t("기억할 취향")} maxlength="200" />
            <button class="btn" type="submit" disabled={!memText.trim()}><Icon name="plus" />{t("추가")}</button>
          </form>
          {#each memory.items as it, i (it.at + it.text)}
            <div class="r">
              {#if editing === i}
                <input class="grow" bind:value={editText} aria-label={t("기억 수정")} onkeydown={(e) => { if (e.key === "Enter" && !e.isComposing && e.keyCode !== 229 && editText.trim()) saveEdit(i); if (e.key === "Escape") editing = null; }} />
                <button class="btn" type="button" onclick={() => saveEdit(i)}>{t("저장")}</button>
                <button class="btn ghost" type="button" onclick={() => (editing = null)}>{t("취소")}</button>
              {:else}
                <div class="txt"><div class="name plain">{it.text}</div><div class="sub">{it.by === "me" ? t("직접 적음") : t("대화에서 기억함")}{#if it.folder}<br /><span title={it.folder}>{t("'{folder}' 폴더에서만", { folder: it.folder.split(/[\\/]/).filter(Boolean).at(-1) ?? "" })}</span>{/if}</div></div>
                <button class="ib" type="button" aria-label={t("수정")} title={t("수정")} onclick={() => { editing = i; editText = it.text; }}><Icon name="edit" /></button>
                <button class="ib danger" type="button" aria-label={t("지우기")} title={t("지우기")} onclick={() => act(async () => { await api.memoryRemove(i); await loadMemory(); })}><Icon name="trash" /></button>
              {/if}
            </div>
          {:else}
            <div class="empty">{t("아직 기억한 취향이 없어요.")}</div>
          {/each}
        </div>
      {/if}

    {:else if ui.settingsPage === "links"}
      {#if ui.policy?.connections === false}
        <div class="notice">{t("관리자 정책으로 도구 연결을 쓸 수 없어요. 추가해 둔 연결도 AI 에게 넘기지 않아요.")}</div>
      {/if}
      <div class="sec"><div class="st"><h3>{t("자주 쓰는 연결")}</h3><p><More text={t("'연결하기'를 누르면 AI 가 대화로 한 단계씩 알려 줘요. 토큰은 AI 에게 보내지 않아요. 안내 없이 직접 넣으려면 '직접 추가'를 눌러요.")} /></p></div></div>
      <div class="cards">
        {#each LINK_CARDS as c (c.name)}
          {@const mine = links.find((l) => l.name === c.name)}
          <!-- 이름만 같은 다른 주소 연결은 이 카드의 연결이 아니다 -->
          {@const done = !!mine && !!cardOf(mine.name, mine.summary, mine.kind) && (mine.tools.length > 0 || !!mine.logged)}
          <div class="lcard">
            <div class="name">{c.title}</div>
            <p>{t(c.what)}</p>
            {#if c.guide}
              <details class="kgd">
                <summary>{t("직접 넣는 방법")}</summary>
                {@render keyGuide(c.guide)}
              </details>
            {:else}
              <p class="sub">{t(c.key)}</p>
            {/if}
            <div class="lacts">
              {#if done}
                <span class="pill ok"><Icon name="check" size={12} />{t("연결됨")}</span>
                <button class="btn ghost" type="button" disabled={ui.policy?.connections === false || starting} onclick={() => startHelper(c)}>{t("도우미 대화 열기")}</button>
              {:else}
                <button class="btn" type="button" disabled={ui.policy?.connections === false || starting} onclick={() => startHelper(c)}>{mine ? t("이어서 연결하기") : t("연결하기")}</button>
                {#if !mine}<button class="btn ghost" type="button" disabled={ui.policy?.connections === false || starting} onclick={() => addCard(c)}>{t("직접 추가")}</button>{/if}
              {/if}
            </div>
          </div>
        {/each}
      </div>
      <div class="sec">
        <div class="st"><h3>{t("다른 서비스 연결")}</h3><p>{t("위에 없는 서비스도 연결할 수 있어요.")}</p></div>
        <button class="btn" type="button" onclick={importLinks}><Icon name="download" />{t("Claude Code 에서 가져오기")}</button>
      </div>
      <details class="card pad other">
        <summary>{t("연결 설정 붙여 넣기")}</summary>
        <p class="sub">{t("서비스 안내에 있는 연결 설정(JSON)이나 명령 줄을 그대로 붙여 넣어 주세요.")}</p>
        <textarea bind:value={linkText} rows="3" placeholder={'{"mcpServers": { … }}'} aria-label={t("연결 설정")}></textarea>
        <div class="end"><button class="btn primary" type="button" disabled={!linkText.trim()} onclick={addLink}><Icon name="plus" />{t("연결 추가")}</button></div>
      </details>
      <div class="sec"><div class="st"><h3>{t("연결한 도구")} <span class="count">{links.length}</span></h3><p>{t("바꾼 연결은 새 요청부터 써요.")}</p></div></div>
      <div class="card">
        {#each links as l (l.name)}
          <div class="r top" class:off={!l.enabled}>
            <span class="ibox"><Icon name={l.kind === "http" ? "globe" : "terminal"} size={18} /></span>
            <div class="txt">
              <div class="name">
                {l.name}
                {#if l.missing.length}<span class="pill bad">{t("채울 칸 있음")}</span>
                {:else if l.needs_ok}<span class="pill bad">{t("연결 확인 전에는 쓰지 않아요")}</span>
                {:else if l.tools.length}<span class="pill ok"><Icon name="check" size={12} />{t("도구 {n}개", { n: l.tools.length })}</span>
                {:else}<span class="pill plain">{t("확인 전")}</span>{/if}
              </div>
              <code class="mono">{l.summary}</code>
              {#if l.missing.length && guideOf(l.name, l.summary, l.kind)}
                <div class="kgbox">
                  <div class="kgt">{t("토큰 받는 방법")}</div>
                  {@render keyGuide(guideOf(l.name, l.summary, l.kind)!)}
                </div>
              {/if}
              {#each l.missing as m}
                {@const k = `${l.name}/${m.place}/${m.key}`}
                {@const g = guideOf(l.name, l.summary, l.kind)}
                <form class="fill" onsubmit={(e) => { e.preventDefault(); fill(l, m.place, m.key); }}>
                  <Icon name="key" />
                  <input type={m.path ? "text" : "password"} bind:value={fills[k]} placeholder={m.label} aria-label={m.label} autocomplete="off" />
                  <button class="btn" type="submit" disabled={!fills[k]?.trim()}>{t("저장")}</button>
                </form>
                {#if g?.check && g.bad && fills[k]?.trim() && !g.check(fills[k].trim())}<p class="kgbad" role="alert">{t(g.bad)}</p>{/if}
              {/each}
              {#if l.tools.length}
                <details class="modes">
                  <summary>{t("도구마다 쓰는 방식")}</summary>
                  {#each l.tools as tool (tool.name)}
                    <label class="mode">
                      <span class="tname"><code>{tool.name}</code>{#if !named(tool.name)}<small>{t("이름에 쓸 수 없는 글자가 있어 늘 막아요.")}</small>{:else if tool.description}<small>{tool.description}</small>{/if}</span>
                      <select disabled={!named(tool.name)} aria-label={t("{link} {tool} 쓰는 방식", { link: l.name, tool: tool.name })} value={l.modes?.[tool.name] ?? (tool.read_only ? "auto" : "ask")}
                        onchange={(e) => act(async () => { await api.linkMode(l.name, tool.name, (e.currentTarget as HTMLSelectElement).value as ToolMode); await loadLinks(); })}>
                        {#each MODES as m (m.value)}<option value={m.value}>{t(m.label)}</option>{/each}
                      </select>
                    </label>
                  {/each}
                </details>
              {/if}
            </div>
            <div class="acts">
            {#if l.login}
              {#if logging === l.name}
                <button class="btn" type="button" onclick={() => api.linkLoginCancel()}>{t("로그인 취소")}</button>
              {:else}
                {#each ui.services.filter((x) => x.id === "Claude Code" || (x.id === "Codex" && l.transport !== "sse")) as sv (sv.id)}
                  <button class="btn" type="button" disabled={!!logging} title={t("{service} 로 브라우저 로그인", { service: sv.name })} onclick={() => login(l, sv.id, sv.name)}>
                    {ui.services.length > 1 ? t("브라우저로 로그인 ({service})", { service: sv.name }) : t("브라우저로 로그인")}
                  </button>
                {/each}
              {/if}
            {/if}
            <button class="btn" type="button" disabled={probing === l.name || l.missing.length > 0} onclick={() => probe(l)}>
              <Icon name="refresh" />{probing === l.name ? t("확인 중") : t("연결 확인")}
            </button>
            <Switch label={t("{name} 켜기", { name: l.name })} checked={l.enabled} onchange={(v) => act(async () => { await api.linkEnable(l.name, v); await loadLinks(); })} />
            <button class="ib danger" type="button" aria-label={t("{name} 지우기", { name: l.name })} title={t("지우기")} onclick={async () => { if (await ui.ask(t("'{name}' 연결을 지울까요?", { name: l.name }), t("지우기"), t("취소"), "danger")) act(async () => { await api.linkRemove(l.name); await loadLinks(); }); }}><Icon name="trash" /></button>
            </div>
          </div>
        {:else}
          <div class="empty">{t("아직 연결한 도구가 없어요.")}</div>
        {/each}
      </div>

    {:else if ui.settingsPage === "extensions"}
      <!-- 일반에 있던 '스킬·에이전트 쓰기'를 이 페이지 맨 위로(이슈 402) -->
      <div class="card">
        <div class="r">
          <div class="txt">
            <div class="name">{t("스킬·에이전트 쓰기")}</div>
            <div class="sub">{t("컴퓨터와 이 폴더에 깔린 스킬·에이전트를 AI 가 골라 써요.")}</div>
          </div>
          <Switch label={t("스킬·에이전트 쓰기")} checked={ui.prefs.extensions ?? true} disabled={ui.policy?.extensions != null} onchange={(v) => ui.setPref("extensions", v)} />
        </div>
      </div>

      {#if !(ui.prefs.extensions ?? true)}
        <div class="notice">{t("지금은 꺼져 있어요. 위 '스킬·에이전트 쓰기'를 켜야 AI 가 써요.")}</div>
      {/if}
      <div class="sec"><div class="st"><h3>{t("새로 만들기")}</h3><p>{t("자주 하는 일을 적으면 AI 가 스킬·에이전트·도구 연결 중 맞는 것을 추천하고, 계획을 확인받은 뒤 지금 보는 대화의 폴더에 만들어요.")}</p></div></div>
      <div class="card pad">
        <textarea bind:value={wish} rows="2" placeholder={t("예: 매주 매출 엑셀을 정리해서 요약 보고서를 만들어요")} aria-label={t("자주 하는 일")}></textarea>
        <div class="end"><button class="btn primary" type="button" disabled={!wish.trim() || !ui.lastChat} onclick={advise}><Icon name="extensions" />{t("추천받기")}</button></div>
      </div>
      <div class="sec">
        <div class="st"><h3>{t("스킬 모음")}</h3><p>{t("자주 하는 일을 위한 스킬이에요. 미리 보고 추가하면 모든 폴더에서 써요. 이미 있는 것은 덮어쓰지 않아요.")}</p></div>
        {#if shelf.some((x) => !x.installed)}
          <button class="btn" type="button" onclick={() => addSkills(shelf.filter((x) => !x.installed).map((x) => x.name))}><Icon name="plus" />{t("이 꾸러미 모두 추가")}</button>
        {/if}
      </div>
      <div class="roles" role="tablist" aria-label={t("직무별 꾸러미")}>
        {#each roles as r (r)}
          <button type="button" role="tab" class="role" aria-selected={(role || roles[0]) === r} onclick={() => (role = r)}>{r}</button>
        {/each}
      </div>
      <div class="card">
        {#each shelf as it (it.name)}
          <div class="r top">
            <span class="ibox"><Icon name="extensions" size={18} /></span>
            <div class="txt">
              <div class="name">{it.title}{#if it.installed}<span class="pill ok"><Icon name="check" size={12} />{t("추가됨")}</span>{/if}</div>
              <div class="sub">{it.summary}</div>
              <div class="sub">{t("이렇게 불러요:")} <code>{it.example}</code></div>
              <details class="peek"><summary>{t("미리 보기")}</summary><pre>{it.body}</pre></details>
            </div>
            <div class="acts">
              {#if !it.installed}<button class="btn" type="button" aria-label={t("{name} 추가", { name: it.title })} onclick={() => addSkills([it.name])}>{t("추가")}</button>{/if}
            </div>
          </div>
        {/each}
      </div>
      {#if ext?.unread.length}<div class="notice">{t("읽지 못한 폴더가 있어요: {folders}", { folders: ext.unread.join(", ") })}</div>{/if}
      <div class="sec">
        <div class="st"><h3>{t("찾은 스킬·에이전트")} <span class="count">{ext?.items.length ?? 0}</span></h3><p>{t("컴퓨터 전체와 지금 보는 대화의 폴더에서 찾았어요.")}</p></div>
        <button class="btn" type="button" onclick={() => (ui.packing = { id: ui.lastChat ?? null })}>{t("팀 꾸러미·스킬 나누기")}</button>
        <button class="btn" type="button" onclick={checkup}><Icon name="extensions" />{t("대화에서 점검받기")}</button>
      </div>
      <div class="card">
        {#each ext?.items ?? [] as it (it.path)}
          <div class="r top" class:off={!it.on}>
            <!-- i18n-ok: 엔진이 보내는 종류 값과 비교 -->
            <span class="ibox"><Icon name={it.kind === "에이전트" ? "bot" : "extensions"} size={18} /></span>
            <div class="txt">
              <div class="name">{it.name}<span class="pill plain">{extWord(it.kind)}</span><span class="pill plain">{extWord(it.scope)}</span></div>
              <div class="sub">{it.description || t("설명이 없어요. 언제 쓰는지 적어 두면 AI 가 더 잘 골라요.")}</div>
              {#each it.problems as p}<div class="sub warn"><Icon name="warn" size={13} />{p}</div>{/each}
            </div>
            <div class="acts">
            {#if !it.linked}
              <Switch label={t("{name} 켜기", { name: it.name })} checked={it.on} onchange={() => act(async () => { await api.extToggle(folder, it.path); await loadExt(); })} />
              <button class="ib danger" type="button" aria-label={t("{name} 휴지통으로", { name: it.name })} title={t("휴지통으로")} onclick={async () => { if (await ui.ask(t("'{name}' 을 휴지통으로 옮길까요?", { name: it.name }), t("휴지통으로"), t("취소"), "danger")) act(async () => { await api.extTrash(folder, it.path); await loadExt(); }); }}><Icon name="trash" /></button>
            {:else}
              <span class="pill plain">{t("다른 곳에서 연결해 둔 것이라 여기서 바꿀 수 없어요")}</span>
            {/if}
            </div>
          </div>
        {:else}
          <div class="empty">{t("찾은 스킬·에이전트가 없어요.")}</div>
        {/each}
      </div>

    {:else if ui.settingsPage === "about"}
      <div class="card">
        <div class="r">
          <span class="ibox"><Icon name="about" size={18} /></span>
          <div class="txt">
            <div class="name">Calcifer {ui.version}{#if !ui.update}<span class="pill ok"><Icon name="check" size={12} />{t("최신")}</span>{/if}</div>
            <div class="sub">{ui.update ? ui.updateReady === ui.update.version ? t("새 버전 {version} 을 받아 두었어요. 누르면 바로 바꾸고 다시 켜요.", { version: ui.update.version }) : (ui.canInstall ? t("새 버전 {version} 이 나왔어요. 받아서 확인한 뒤 앱을 다시 켜요.", { version: ui.update.version }) : t("새 버전 {version} 이 나왔어요.", { version: ui.update.version })) : t("새 버전은 하루에 한 번 확인해요.")}</div>
          </div>
          {#if ui.update}
            <button class="btn primary" type="button" disabled={ui.installing !== null} onclick={() => ui.openUpdate()}>
              <Icon name="download" />{ui.installing === null ? (ui.canInstall ? t("업데이트하고 다시 켜기") : t("새 버전 받기")) : ui.installing < 0 ? t("받는 중") : t("받는 중 {pct}%", { pct: ui.installing })}
            </button>
          {:else}
            <button class="btn" type="button" disabled={checking} onclick={checkUpdate}><Icon name="refresh" />{checking ? t("확인 중") : t("지금 확인")}</button>
          {/if}
        </div>
        {#if ui.canInstall}
          <div class="r">
            <span class="ibox"><Icon name="download" size={18} /></span>
            <div class="txt">
              <div class="name">{t("새 버전 미리 받아 두기")}</div>
              <div class="sub">{t("새 버전이 나오면 뒤에서 받아 두고, 다시 켤지 물어봐요. 끄면 알림만 보여요.")}</div>
            </div>
            <Switch label={t("새 버전 미리 받아 두기")} checked={ui.prefs.auto_update ?? true}
              onchange={(v) => {
                // 끄면 받아 둔 것도 버린다: 나중에 옛 버전이 깔리지 않게(코드 리뷰)
                if (!v) { ui.updateReady = null; void api.updateDiscard().catch(() => {}); }
                void ui.setPref("auto_update", v).then(() => { if (v) void ui.prepareUpdate(); });
              }} />
          </div>
        {/if}
        {#if ghNew}
          <div class="r">
            <span class="ibox"><Icon name="terminal" size={18} /></span>
            <div class="txt">
              <div class="name">{t("GitHub 연결 프로그램(gh)")}</div>
              {#if ghUp.busy}
                <div class="sub" role="status">{t("GitHub 공식 배포처에서 받고 있어요(1분 안팎).")}</div>
              {:else if ghUp.msg?.err}
                <div class="sub warn" role="alert">{ghUp.msg.text}</div>
              {:else}
                <div class="sub">{t("새 버전 {latest} 이 나왔어요. 지금 버전은 {now} 이에요.", ghNew)}</div>
              {/if}
            </div>
            <button class="btn" type="button" onclick={() => (ghUp.busy ? ghUp.cancel() : ghUp.run())}>
              {#if ghUp.busy}{t("취소")}{:else}<Icon name="download" />{t("업데이트")}{/if}
            </button>
          </div>
        {/if}
        <div class="r">
          <span class="ibox"><Icon name="external" size={18} /></span>
          <div class="txt">
            <div class="name">{t("GitHub 저장소")}</div>
            <div class="sub">{t("새 소식·버전 기록·소스를 볼 수 있어요.")}</div>
            <code class="mono">{REPO_PAGE.replace("https://", "")}</code>
          </div>
          <button class="btn" type="button" onclick={() => api.openUrl(REPO_PAGE).catch((e) => ui.say(errText(e), true))}>
            <Icon name="external" />{t("열기")}
          </button>
        </div>
        <div class="r">
          <span class="ibox"><Icon name="folder" size={18} /></span>
          <div class="txt"><div class="name">{t("기록 폴더")}</div><div class="sub">{t("대화 기록·기억·연결 설정은 이 컴퓨터의 이 폴더에만 저장돼요.")}</div><code class="mono">{dataDir ?? ""}</code></div>
        </div>
      </div>
      <div class="sec"><div class="st"><h3>{t("문제 알리기")}</h3><p><More text={t("무슨 일이 있었는지 적으면 앱 버전·운영체제·최근 오류 알림·꺼진 기록을 붙인 글을 만들어요. 보내기 전에 글을 다 볼 수 있고, 경로의 사용자 이름은 가려요.")} /></p></div></div>
      <div class="card report">
        <textarea bind:value={what} rows="3" placeholder={t("예: 보내기를 눌렀는데 답이 오지 않아요")} aria-label={t("무슨 일이 있었나요")}></textarea>
        <details class="peek"><summary>{t("보낼 글 보기")}</summary><pre>{report}</pre></details>
        <div class="acts">
          <button class="btn" type="button" onclick={() => copyText(report, t("알림 글을 복사했어요."))}>{t("글 복사")}</button>
          <button class="btn" type="button" onclick={sendReport}>{t("GitHub 에 알리기")}</button>
        </div>
        <p class="sub">{t("GitHub 에 알리면 글을 복사한 뒤 새 이슈 페이지를 열어요. 붙여 넣고 올리면 누구나 볼 수 있으니 비밀값은 지워 주세요.")}</p>
      </div>
      <div class="sec"><div class="st"><h3>{t("Calcifer 가 일하는 순서")}</h3></div></div>
      <ol class="card steps">
        {#each WORKFLOW as [head, text], i}
          <li class="r"><span class="no" aria-hidden="true">{i + 1}</span><div class="txt"><div class="name">{t(head)}</div><div class="sub">{t(text)}</div></div></li>
        {/each}
      </ol>
      <div class="sec"><div class="st"><h3>{t("단축키")}</h3></div></div>
      <div class="card">
        {#each [[t("보내기"), ["Enter"]], [t("줄 바꾸기"), ["Shift", "Enter"]], [t("새 대화"), ["⌘", "N"]], [t("탭 닫기"), ["⌘", "W"]], [t("설정 열기"), ["⌘", ","]]] as [what, keys]}
          <div class="r slim"><div class="txt"><div class="name plain">{what}</div></div><span class="keys">{#each keys as k}<kbd>{k}</kbd>{/each}</span></div>
        {/each}
      </div>
    {/if}
  </section>
</div>

<style>
  .settings { flex: 1; display: flex; min-height: 0; overflow-y: auto; scrollbar-gutter: stable; }
  /* align-self: 늘어나면(stretch) 높이가 창에 맞춰져 내용이 넘치고, 맨 아래 여백이 스크롤 끝에서 사라진다(이슈 303) */
  /* 큰 화면에서 왼쪽에 붙지 않게 남은 칸 가운데에 둔다(이슈 389). 자동 여백은 flex: 1 과 함께 쓰면 늘어나지 않아 폭을 직접 준다 */
  .body { box-sizing: border-box; width: 100%; margin-inline: auto; align-self: flex-start; padding: 36px 44px 56px; max-width: 820px; display: flex; flex-direction: column; gap: 12px; word-break: keep-all; }
  .top { margin-bottom: 14px; }
  .top h2 { margin: 0; font-size: var(--fs-title); font-weight: 700; }
  .top p { margin: 6px 0 0; color: var(--text-2); text-wrap: pretty; }

  .sec { display: flex; align-items: flex-end; gap: 16px; margin-top: 18px; flex-wrap: wrap; }
  .sec:first-of-type { margin-top: 0; }
  .st { flex: 1 1 280px; min-width: 0; }
  .st h3 { margin: 0; font-size: var(--fs-section); font-weight: 600; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .st h4 { margin: 0; font-size: var(--fs-body); font-weight: 600; }
  .st p { margin: 3px 0 0; color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; }
  .steps { list-style: none; margin: 0; padding: 0; }
  .steps .no {
    width: 24px; height: 24px; flex: none; border-radius: 999px; display: grid; place-items: center;
    background: var(--surface-selected); color: var(--text-2); font-size: var(--fs-small); font-weight: 600;
  }
  .count { font-size: var(--fs-tiny); font-weight: 600; color: var(--text-2); border: 1px solid var(--border); border-radius: 999px; padding: 1px 8px; }

  .card { border: 1px solid transparent; box-shadow: var(--shadow-card); border-radius: var(--r-xl); background: var(--surface); padding: 0 20px; }
  .card.pad { padding: 16px 20px; display: flex; flex-direction: column; gap: 10px; }
  .r { display: flex; align-items: center; gap: 14px; padding: 16px 0; min-height: 40px; }
  .r + .r, .r + .empty, form.r + .r { border-top: 1px solid var(--border); }
  .r.top { align-items: flex-start; }
  .r.wrap { flex-wrap: wrap; row-gap: 10px; }
  .r.wrap .txt { flex: 1 1 220px; }
  .acts { flex: none; display: flex; align-items: center; gap: 10px; min-height: 36px; }
  .r.slim { padding: 11px 0; }
  .r.off .ibox { opacity: .5; }
  .txt { flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .name { font-weight: 600; display: flex; align-items: center; gap: 8px; flex-wrap: wrap; overflow-wrap: anywhere; }
  .name.plain { font-weight: 400; }
  .sub { color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; display: flex; gap: 5px; align-items: center; flex-wrap: wrap; }
  .sub.warn { color: var(--danger); }
  .mono { font: var(--fs-tiny)/1.5 "SF Mono", Menlo, monospace; color: var(--text-2); overflow-wrap: anywhere; word-break: break-all; }
  .ibox {
    flex: none; width: 36px; height: 36px; display: grid; place-items: center; border-radius: var(--r-md);
    border: 1px solid var(--border); background: var(--bg); color: var(--text-2);
  }
  .withicon { gap: 10px; }

  /* 카드 높이가 같아도 글 줄 수가 달라 단추 줄이 어긋난다: 아래로 붙인다 */
  .lacts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; margin-top: auto; padding-top: 4px; }

  .meter { flex: none; display: flex; align-items: center; gap: 12px; }
  .meter b { width: 44px; text-align: right; font-variant-numeric: tabular-nums; }
  .bar { width: 160px; height: 6px; border-radius: 3px; background: var(--surface-hover); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--success); border-radius: 3px; }
  .bar i.warn { background: var(--accent); }

  .empty { color: var(--text-3); padding: 18px 0; font-size: var(--fs-small); text-wrap: pretty; }
  .notice { padding: 12px 16px; border: 1px solid transparent; border-radius: var(--r-lg); background: var(--surface-hover); font-size: var(--fs-small); }

  select { flex: none; min-width: 180px; }
  textarea { font: var(--fs-small)/1.5 "SF Mono", Menlo, monospace; }
  .add input, .r .grow { flex: 1 1 auto; }
  .site { overflow-wrap: anywhere; min-width: 5em; }
  /* 카메라가 읽게 어두운 테마에서도 밝은 바탕에 어두운 칸 */
  .qr { flex-wrap: wrap; }
  .qr .txt { flex: 1 1 14em; }
  .qr .qb { display: flex; gap: 4px; }
  .qr svg { flex: none; width: 168px; height: 168px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--qr-bg); }
  .help summary { color: var(--text-2); }
  .help ol { margin: 8px 0 0; padding-left: 20px; color: var(--text-2); }
  .help li + li { margin-top: 4px; }
  .qr path { fill: var(--qr-ink); }
  .bundle { display: block; color: var(--text-3); font-size: var(--fs-tiny); overflow-wrap: anywhere; }
  .picks { list-style: none; margin: 0 0 12px; padding: 4px; max-height: 280px; overflow: auto; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg); }
  .picks li { display: flex; align-items: center; gap: 10px; padding: 6px 8px; border-radius: var(--r-sm); }
  .picks li:hover { background: var(--surface-hover); }
  .picks .grow { flex: 1 1 auto; min-width: 0; }
  .ask { display: flex; align-items: center; gap: 8px; flex: none; }
  .ask-l { color: var(--text-2); font-size: var(--fs-small); white-space: nowrap; }
  .picks .hint { color: var(--text-3); font-size: var(--fs-small); }
  .fill { display: flex; align-items: center; gap: 8px; margin-top: 6px; color: var(--text-3); }
  .fill input { flex: 1 1 auto; }
  .end { display: flex; justify-content: flex-end; }
  .roles { display: flex; flex-wrap: wrap; gap: 6px; margin: 0 0 10px; }
  .role { border: 1px solid var(--border); background: var(--surface); color: var(--text-2); border-radius: var(--r-xl); padding: 4px 12px; font: inherit; font-size: var(--fs-small); cursor: pointer; }
  .role[aria-selected="true"] { background: var(--surface-selected); color: var(--text-1); border-color: var(--border-strong); }
  .peek { margin-top: 6px; }
  .report { padding: 12px 20px; display: flex; flex-direction: column; gap: 8px; }
  .report textarea { font-family: inherit; }
  .report .acts { justify-content: flex-end; }
  .report .sub { margin: 0; color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; }
  .peek summary { color: var(--text-2); font-size: var(--fs-small); }
  .peek pre { margin: 6px 0 0; padding: 8px 10px; max-height: 240px; overflow: auto; white-space: pre-wrap; border-radius: var(--r-sm); background: var(--surface-hover); font: var(--fs-tiny)/1.5 "SF Mono", Menlo, Consolas, monospace; color: var(--text-1); }
  .prep .txt { gap: 6px; }
  .prep-acts { display: flex; margin-bottom: 4px; }
  .txt code { font: var(--fs-tiny)/1.4 "SF Mono", Menlo, Consolas, monospace; overflow-wrap: anywhere; }
  .keyrow { display: flex; gap: 8px; flex-wrap: wrap; }
  .keyrow input { flex: 1 1 14em; min-width: 0; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(16em, 1fr)); gap: 10px; }
  .lcard { border: 1px solid transparent; box-shadow: var(--shadow-card); border-radius: var(--r-lg); background: var(--surface); padding: 12px 14px; display: flex; flex-direction: column; gap: 6px; word-break: keep-all; }
  .lcard p { margin: 0; font-size: var(--fs-small); color: var(--text-2); }
  .lcard .sub { font-size: var(--fs-tiny); color: var(--text-3); }
  .lcard .btn { align-self: flex-start; }
  .kg { margin: 6px 0 8px; padding-left: 1.4em; display: flex; flex-direction: column; gap: 4px; font-size: var(--fs-small); color: var(--text-2); text-wrap: pretty; word-break: keep-all; overflow-wrap: anywhere; }
  /* 직접 넣는 길은 보조: 카드에서 가장 진한 것이 '연결하기'가 되게 회색으로(이슈 431 사용자 관점 리뷰) */
  .kgd summary { font-size: var(--fs-small); color: var(--text-2); }
  .kgbox { margin-top: 8px; padding: 10px 12px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg); }
  .kgt { font-size: var(--fs-small); font-weight: 600; color: var(--text-1); }
  .card .txt p.kgbad { margin: 4px 0 0; font-size: var(--fs-small); color: var(--danger); text-wrap: pretty; }
  .modes { margin-top: 6px; font-size: var(--fs-small); }
  .other { display: block; }
  .other textarea { display: block; width: 100%; box-sizing: border-box; }
  .other > :not(summary) { margin-top: 10px; }
  .modes summary { color: var(--text-2); }
  .mode { display: flex; gap: 8px; align-items: center; padding: 4px 0; }
  .tname { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .tname code { overflow-wrap: anywhere; }
  .tname small { color: var(--text-3); font-size: var(--fs-tiny); }

  #confirm-desc { display: block; }
  #confirm-desc > div { color: var(--text-3); }
  #confirm-desc > div.picked { color: var(--text-2); }
  #confirm-desc > div + div { margin-top: 4px; }

  .btn { flex: none; white-space: nowrap; }
  .ib {
    flex: none; width: 32px; height: 32px; display: grid; place-items: center; border: 0; border-radius: var(--r-md);
    background: none; color: var(--text-3); cursor: pointer;
  }
  .ib:hover { background: var(--surface-hover); color: var(--text-1); }
  .ib.danger:hover { color: var(--danger); }
  .ib:focus-visible, select:focus-visible, input:focus-visible, textarea:focus-visible {
    outline: 2px solid var(--focus); outline-offset: 2px;
  }
  .keys { display: inline-flex; gap: 4px; }
  kbd {
    font: var(--fs-tiny)/1 "SF Mono", Menlo, monospace; min-width: 22px; text-align: center; padding: 5px 7px;
    border: 1px solid var(--border-strong); border-bottom-width: 2px; border-radius: var(--r-sm); background: var(--bg); color: var(--text-2);
  }
  @media (max-width: 720px) {
    .body { padding: 24px 20px 40px; }
    .r { flex-wrap: wrap; }
    .bar { width: 110px; }
  }
  .cur { font-weight: 400; color: var(--text-3); font-size: var(--fs-small); }
  /* 메일은 길 수 있어 넘칠 때만 끊는다 */
  .who { overflow-wrap: anywhere; }
  .who.mail { display: block; }
</style>
