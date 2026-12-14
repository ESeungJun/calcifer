// 화면 전체 상태: 왼쪽 목록, 위쪽 탭, 고른 탭, 화면 설정. 대화 내용은 Chat 이 따로 읽는다.
import { listen } from "@tauri-apps/api/event";
import { api, errText, type Limits, type Prefs, type Row, type Prs, type ServiceId, type ServiceInfo } from "../app";

export const SETTINGS = "settings";
export const START = "start";

/** 설정 메뉴(왼쪽 패널이 이 목록으로 바뀐다) */
export const SETTINGS_PAGES = [
  ["general", "일반"],
  ["screen", "화면"],
  ["usage", "사용량"],
  ["memory", "기억"],
  ["links", "도구 연결"],
  ["extensions", "스킬·에이전트"],
  ["about", "정보"],
] as const;

/** 이 시간(초)보다 오래된 사용량 값은 저절로 새로 받는다 */
const USAGE_STALE = 15 * 60;

type RunEvent = { id: string; kind: "live" | "messages" | "list" | "usage" };

class Ui {
  rows = $state<Row[]>([]);
  tabs = $state<string[]>([]);
  active = $state<string | null>(null);
  prefs = $state<Prefs>({});
  version = $state("");
  services = $state<ServiceInfo[]>([]);
  efforts = $state<string[]>(["자동", "빠르게", "균형", "깊게"]);
  toast = $state<{ text: string; error: boolean } | null>(null);
  /** 대화마다 바뀐 횟수. Chat 이 보고 다시 읽는다 */
  ticks = $state<Record<string, number>>({});
  /** 대화 내용이 바뀐 때(차례가 끝나거나 확인을 받은 때)만 오르는 수. 진행 중 활동마다 오르는 ticks 와 달리 무거운 읽기(저장 기록)에 쓴다 */
  msgTicks = $state<Record<string, number>>({});
  /** 검토 요청을 받아 둔 것(대화별, 받은 시각). 패널이 대화마다 새로 만들어져도 1분 안에는 다시 받지 않는다 */
  prsCache: Record<string, { at: number; prs: Prs }> = {};
  /** 시작 화면에서 고른 폴더로 대화를 만들 때 쓸 '새 대화' 탭 */
  startFolder = $state<string | null>(null);
  /** 설정 페이지에서 고른 칸 */
  settingsPage = $state("general");
  /** 새 버전(있으면) */
  update = $state<{ version: string; url: string } | null>(null);
  /** 결과 공유 창을 띄운 대화(목록 ⋯ 메뉴, 변경 요약 카드에서 연다) */
  sharing = $state<string | null>(null);
  /** 좁은 창(1100px 미만)에서 덮어 연 오른쪽 패널. 넓은 창의 열림은 prefs.files_open 에 남긴다 */
  panelNarrow = $state(false);

  share(id: string) {
    this.sharing = id;
  }

  /** 오른쪽 패널이 보이는지(창 너비에 따라 다른 값을 본다) */
  panelShown(width: number): boolean {
    return width >= 1100 ? (this.prefs.files_open ?? true) : this.panelNarrow;
  }

  setPanel(width: number, open: boolean) {
    if (width >= 1100) this.setPref("files_open", open);
    else this.panelNarrow = open;
  }
  /** 창 안 확인 상자(웹뷰 confirm 대신) */
  asking = $state<{ text: string; yes: string; no: string; resolve: (v: boolean) => void } | null>(null);
  /** 마지막으로 본 대화(설정에서 점검 결과를 받을 곳) */
  lastChat = $state<string | null>(null);
  /** 서비스별 요금제 한도(왼쪽 아래 사용량 줄·설정 › 사용량이 함께 쓴다) */
  limits = $state<Limits[]>([]);
  /** 초기화까지 남은 시간을 줄이려고 30초마다 바뀌는 지금 시각(초) */
  now = $state(Math.floor(Date.now() / 1000));
  refreshingUsage = $state<string | null>(null);
  ready = false;

  row(id: string): Row | undefined {
    return this.rows.find((r) => r.id === id);
  }

  async init() {
    api.appInfo().then((i) => (this.version = i?.version ?? "")).catch(() => {});
    api.services().then((s) => (this.services = s ?? [])).catch(() => {});
    api.efforts().then((e) => e?.length && (this.efforts = e)).catch(() => {});
    try {
      this.prefs = (await api.prefs()) ?? {};
    } catch {
      this.prefs = {};
    }
    this.applyTheme();
    await this.refresh();
    const ids = new Set(this.rows.map((r) => r.id));
    this.tabs = (this.prefs.tabs ?? []).filter((t) => ids.has(t) || t === SETTINGS);
    if (this.tabs.length) this.select(this.tabs[0]);
    else if (this.rows.length) this.open(this.rows[0].id);
    else this.openStart();
    try {
      await listen<RunEvent>("run", (e) => this.onEvent(e.payload));
      // 컴퓨터 알림을 보고 돌아오면 그 대화를 연다(#122)
      await listen<string>("open-chat", (e) => {
        if (this.rows.some((r) => r.id === e.payload)) this.open(e.payload);
      });
    } catch {
      // 시험(mockIPC)에서는 이벤트가 없다
    }
    this.ready = true;
    this.loadLimits();
    setInterval(() => {
      this.now = Math.floor(Date.now() / 1000);
      this.autoUsage();
    }, 30_000);
    setTimeout(() => this.autoUsage(), 5_000);
    api.updateCheck().then((u) => (this.update = u ?? null)).catch(() => {});
  }

  onEvent(e: RunEvent) {
    if (e.kind === "usage") return void this.loadLimits();
    if (e.kind === "list" || e.kind === "live") this.refresh();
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

  /** 한 서비스의 한도를 지금 새로 받는다(가장 작은 모델로 짧은 요청 한 번) */
  async refreshUsage(id: ServiceId, quiet = false) {
    if (this.refreshingUsage) return;
    this.refreshingUsage = id;
    try {
      this.limits = (await api.usageRefresh(id)) ?? this.limits;
    } catch (e) {
      if (!quiet) this.say(errText(e), true);
    } finally {
      this.refreshingUsage = null;
    }
  }

  /** 켜져 있으면 15분보다 오래된(또는 없는) 값을 저절로 새로 받는다. 일하는 대화가 있으면 그 요청이 값을 주므로 건너뛴다. */
  async autoUsage() {
    if (this.prefs.usage_auto === false || this.refreshingUsage) return;
    if (this.rows.some((r) => r.status === "running" || r.status === "waiting")) return;
    for (const sv of this.services) {
      const key = sv.id === "Codex" ? "codex" : "claude";
      const at = this.limits.find((l) => l.service === key)?.at ?? 0;
      if (this.now - at < USAGE_STALE) continue;
      const ready = await api.readiness(sv.id).catch(() => "unknown");
      if (ready !== "ready") continue;
      await this.refreshUsage(sv.id, true);
      return; // 한 번에 하나씩
    }
  }

  async refresh() {
    try {
      this.rows = (await api.list()) ?? [];
    } catch {
      // 목록을 못 읽으면 지난 목록을 그대로 둔다
    }
  }

  applyTheme() {
    const t = this.prefs.theme ?? "system";
    if (t === "system") document.documentElement.removeAttribute("data-theme");
    else document.documentElement.setAttribute("data-theme", t);
  }

  async setPref<K extends keyof Prefs>(key: K, value: Prefs[K]) {
    this.prefs[key] = value;
    if (key === "theme") this.applyTheme();
    try {
      await api.setPref(key, value ?? null);
    } catch (e) {
      this.say(errText(e), true);
    }
  }

  saveTabs() {
    const keep = this.tabs.filter((t) => t !== START);
    this.setPref("tabs", keep);
  }

  select(key: string) {
    this.active = key;
    const isChat = key !== SETTINGS && key !== START;
    if (isChat) this.lastChat = key;
    api.setOpen(isChat ? key : null).catch(() => {});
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

  openStart(folder: string | null = null) {
    this.startFolder = folder;
    if (!this.tabs.includes(START)) this.tabs = [...this.tabs, START];
    this.select(START);
  }

  openSettings(page?: string) {
    if (page) this.settingsPage = page;
    if (!this.tabs.includes(SETTINGS)) {
      this.tabs = [...this.tabs, SETTINGS];
      this.saveTabs();
    }
    this.select(SETTINGS);
  }

  close(key: string) {
    const i = this.tabs.indexOf(key);
    if (i < 0) return;
    this.tabs = this.tabs.filter((t) => t !== key);
    this.saveTabs();
    if (this.active === key) {
      const next = this.tabs[Math.min(i, this.tabs.length - 1)];
      if (next) this.select(next);
      else {
        this.active = null;
        api.setOpen(null).catch(() => {});
      }
    }
  }

  /** 폴더를 골라(또는 받은 폴더로) 새 대화를 만들고 연다 */
  async startIn(folder: string) {
    try {
      const id = await api.create(folder);
      await this.refresh();
      this.open(id);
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
    try {
      await api.remove(id);
      this.close(id);
      await this.refresh();
    } catch (e) {
      this.say(errText(e), true);
    }
  }

  ask(text: string, yes = "확인", no = "취소"): Promise<boolean> {
    return new Promise((resolve) => (this.asking = { text, yes, no, resolve }));
  }

  answer(v: boolean) {
    const a = this.asking;
    this.asking = null;
    a?.resolve(v);
  }

  /** 설정을 닫고 보던 대화(없으면 시작 화면)로 돌아간다 */
  leaveSettings() {
    const back = this.lastChat && this.tabs.includes(this.lastChat) ? this.lastChat : null;
    this.close(SETTINGS);
    if (back) this.select(back);
    else if (!this.active) this.openStart();
  }

  openUpdate() {
    if (this.update) api.openUrl(this.update.url).catch((e) => this.say(errText(e), true));
  }

  say(text: string, error = false) {
    this.toast = { text, error };
    const mine = this.toast;
    setTimeout(() => {
      if (this.toast === mine) this.toast = null;
    }, 4200);
  }
}

export const ui = new Ui();
