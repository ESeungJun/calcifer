<script lang="ts">
  // 창 안 설정 페이지(#99). 메뉴는 왼쪽 패널(Sidebar)이 설정 메뉴로 바뀌어 보여 준다.
  import ServiceSetup from "./ServiceSetup.svelte";
  import {
    api, errText, type AppInfo, type Choice, type ExtItem, type ShopShelf, type LinkView, type MemoryView, type Readiness, type ServiceId,
    type KeyView,
    type ToolMode,
  } from "../app";
  import Icon from "./Icon.svelte";
  import { LANGS, lang, t } from "../i18n/index.svelte";
  import { LINK_CARDS, type LinkCard } from "./linkcards";
  import ServiceIcon from "./ServiceIcon.svelte";
  import Switch from "./Switch.svelte";
  import { SETTINGS_PAGES, ui } from "./store.svelte";
  import { isMac } from "./os";
  import { ago } from "./time";
  import { copyText } from "./clipboard";
  import { bugReport, ISSUE_PAGE } from "./report";
  import { MAX_SITES, siteOrigin } from "./sites";

  // 창을 닫을 때 고른 값마다 무엇이 일어나는지(#155). 아이콘 자리·끝내는 법은 OS 마다 다르다
  const place = isMac ? "메뉴 막대" : "작업 표시줄 오른쪽 아래";
  const CLOSE_SUB = {
    auto: `AI 가 일하는 중이면 ${place}에 남아 끝까지 일하고, 다 끝나면 Calcifer 도 끝나요.`,
    tray: `일이 없어도 ${place}에 남아요. 완전히 끝내려면 ${isMac ? "⌘Q 를" : "아이콘 메뉴의 '끝내기'를"} 눌러요.`,
    quit: "바로 끝내요. 일하는 대화가 있으면 먼저 물어봐요.",
  } as const;

  /** 확인 방식(이슈 149), 기본은 꼼꼼히 */
  const mode = $derived(ui.prefs.confirm ?? "careful");
  const title = $derived(SETTINGS_PAGES.find(([k]) => k === ui.settingsPage)?.[1] ?? "설정");
  const LEAD: Record<string, string> = {
    general: "AI 서비스 연결 상태와 새 요청의 기본값을 정해요.",
    screen: "Calcifer 의 모양을 정해요.",
    usage: "서비스별 요금제 사용량이에요. AI 가 답할 때 함께 알려 주는 값이에요.",
    memory: "답의 말투·형식을 맞추려고 기억하는 취향이에요. 개인정보·비밀값은 기억하지 않고, 이 컴퓨터에만 저장돼요.",
    links: "노션·구글 드라이브 같은 바깥 서비스를 AI 가 쓰게 연결해요. 열쇠 값은 이 컴퓨터에만 저장되고 화면에는 가려서 보여요.",
    extensions: "스킬은 반복하는 작업 방법, 에이전트는 일을 나눠 맡는 도우미예요. 대화에서 \"이런 일을 자주 해요\"라고 적으면 AI 가 알맞은 것을 추천해 이 폴더에 만들어 줘요.",
    about: "버전과 기록 폴더, 단축키예요.",
  };
  const svcKey = (id: ServiceId) => (id === "Codex" ? "codex" : "claude");
  let models = $state<Choice[]>([{ label: "기본 모델", value: null }]);
  let ready = $state<Record<string, Readiness | "checking">>({});
  // 웹사이트 대신 조작(이슈 148)
  let siteText = $state("");
  const browseSites = $derived(ui.prefs.browse_sites ?? []);
  function addSite() {
    const o = siteOrigin(siteText);
    if (!o) return ui.say("사이트 주소로 읽지 못했어요. 예: naver.com", true);
    if (browseSites.includes(o)) return ui.say("이미 허락한 사이트예요.");
    if (browseSites.length >= MAX_SITES) return ui.say(`사이트는 ${MAX_SITES}곳까지 허락할 수 있어요.`, true);
    ui.setPref("browse_sites", [...browseSites, o]);
    siteText = "";
  }
  // 휴대폰으로 확인하기(이슈 156): 켜 둔 주소. 앱을 끄면 함께 꺼진다
  let phoneUrl = $state<string | null>(null);
  let phoneBusy = $state(false);
  $effect(() => {
    api.approveGet().then((l) => (phoneUrl = l?.url ?? null)).catch(() => {});
  });
  async function phoneOn() {
    phoneBusy = true;
    try {
      phoneUrl = (await api.approveStart()).url;
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      phoneBusy = false;
    }
  }
  async function phoneOff() {
    try {
      await api.approveStop();
      phoneUrl = null;
    } catch (e) {
      ui.say(errText(e), true);
    }
  }
  let dataDir = $state<string | null>(null);
  let info = $state<AppInfo | null>(null);
  /** 문제 알리기(이슈 160) */
  let what = $state("");
  const report = $derived(bugReport({ what, version: ui.version, os: info?.os ?? "", arch: info?.arch ?? "", errors: ui.errors }));
  async function sendReport() {
    if (await copyText(report, "알림 글을 복사했어요. GitHub 페이지에 붙여 넣어 주세요.")) api.openUrl(ISSUE_PAGE).catch((e) => ui.say(errText(e), true));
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
  let keys = $state<KeyView[]>([]);
  let keyText = $state<Record<string, string>>({});

  async function saveKey(sv: ServiceId, key: string | null) {
    try {
      keys = await api.keySet(sv, key);
      keyText[sv] = "";
      ui.say(key ? "회사 키를 넣었어요. 새 요청부터 이 키로 써요." : "회사 키를 지웠어요. 새 요청부터 로그인한 요금제로 써요.");
    } catch (e) {
      ui.say(errText(e), true);
    }
  }
  const now = $derived(ui.now);

  $effect(() => {
    api.models(ui.prefs.service ?? "Claude Code").then((m) => (models = m)).catch(() => {});
  });

  function recheck() {
    for (const sv of ui.services) {
      ready[sv.id] = "checking";
      api.readiness(sv.id).then((r) => (ready[sv.id] = r)).catch(() => (ready[sv.id] = "unknown"));
    }
  }

  async function checkUpdate() {
    checking = true;
    try {
      ui.update = await api.updateCheck();
      ui.say(ui.update ? `새 버전 ${ui.update.version} 이 있어요.` : "지금 쓰는 버전이 가장 새 버전이에요.");
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      checking = false;
    }
  }

  const READY: Record<string, [string, "ok" | "bad" | "plain"]> = {
    ready: ["쓸 수 있음", "ok"], missing: ["설치 안 됨", "bad"], logged_out: ["로그인 필요", "bad"],
    unknown: ["확인 못 함", "plain"], checking: ["확인하는 중", "plain"],
  };

  $effect(() => {
    const p = ui.settingsPage;
    if (p === "general") recheck();
    if (p === "about") api.appInfo().then((i) => { info = i; dataDir = i?.data_dir ?? null; }).catch(() => {});
    if (p === "usage") recheck();
    if (p === "usage") ui.loadLimits();
    if (p === "usage") api.keysGet().then((k) => (keys = k)).catch(() => {});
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
      if (added.length) parts.push(`${added.join(", ")} 을(를) 더했어요. 입력창에 / 를 치면 부를 수 있어요.`);
      if (skipped.length) parts.push(`${skipped.join(", ")} 은(는) 이미 있어서 그대로 두었어요.`);
      ui.say(parts.join(" "));
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  function left(at: number | null) {
    if (!at) return "";
    const s = Math.max(0, Math.round(at - now));
    const d = Math.floor(s / 86400);
    const h = Math.floor((s % 86400) / 3600);
    const m = Math.floor((s % 3600) / 60);
    if (d) return `${d}일 ${h}시간 후 초기화`;
    if (h) return `${h}시간 ${m}분 후 초기화`;
    return `${m}분 후 초기화`;
  }



  async function addMemory() {
    const t = memText.trim();
    if (!t) return;
    await act(async () => {
      await api.memoryAdd(t);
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

  const MODES: { value: ToolMode; label: string }[] = [
    { value: "auto", label: "그냥 쓰기" },
    { value: "ask", label: "확인한 뒤에만" },
    { value: "block", label: "막기" },
  ];

  async function addCard(c: LinkCard) {
    await act(async () => {
      await api.linkAdd(c.config);
      await loadLinks();
      ui.say(`${c.title} 연결을 더했어요. 아래에서 토큰을 넣고 '연결 확인'을 눌러 주세요.`);
    });
  }

  async function addLink() {
    await act(async () => {
      const names = await api.linkAdd(linkText);
      linkText = "";
      await loadLinks();
      ui.say(`연결을 더했어요: ${names.join(", ")}. '연결 확인'으로 켜지는지 봐 주세요.`);
    });
  }

  async function importLinks() {
    await act(async () => {
      const names = await api.linkImport();
      await loadLinks();
      ui.say(names.length ? `Claude Code 에서 가져왔어요: ${names.join(", ")}` : "가져올 연결이 없어요.");
    });
  }

  async function probe(l: LinkView) {
    if (l.needs_ok && !(await ui.ask(`'${l.program}' 프로그램을 이 컴퓨터에서 실행해 연결을 확인해요. 믿을 수 있는 설정일 때만 진행해 주세요. 확인한 뒤에는 AI 도 이 연결을 써요.`, "실행해서 확인", "그만두기"))) return;
    probing = l.name;
    try {
      const out = await api.linkProbe(l.name, l.needs_ok);
      if (out.ok) ui.say(`연결됐어요. 도구 ${out.tools.length}개를 쓸 수 있어요.`);
      else ui.say(out.problem || "연결하지 못했어요.", true);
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
    ui.say(`브라우저에서 로그인 창이 열려요. 허락하면 ${label} 대화에서 '${l.name}' 을 쓸 수 있어요.`);
    try {
      await api.linkLogin(l.name, service);
      ui.say(`로그인했어요. 이제 ${label} 대화에서 '${l.name}' 을 써요.`);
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
    }, "저장했어요.");
  }

  // 사람이 알아야 할 순서만 쉬운 말로(1.x 「일하는 순서」 창, F11). AI 지시문과는 따로 둔다
  const WORKFLOW = [
    ["먼저 읽고 답해요", "질문이면 폴더를 읽기만 하고 답해요. 파일은 바꾸지 않아요."],
    ["바꿀 일이 있으면 먼저 물어봐요", "무엇을 어떻게 바꿀지 대화 안 카드로 보여 드리고 '변경 시작'을 누르셔야 바꿔요. 설정 › 일반 › 확인 방식에서 '믿고 맡기기'로 바꾸면 바로 바꿔요."],
    ["바꾸기 전에 사본을 남겨요", "마음에 안 들면 변경 요약 카드의 '변경 되돌리기'로 원래대로 돌릴 수 있어요."],
    ["설계하고, 만들고, 안전한지 살펴봐요", "같은 폴더에서 세 번 바꿀 때마다 한 번은 코드도 정리해요."],
  ] as const;

  let wish = $state("");
  /** 말풍선 아래 표시할 모델 이름(입력창과 같은 목록에서 찾는다) */
  async function modelLabel(): Promise<string> {
    const service = ui.prefs.service ?? "Claude Code";
    const list = await api.models(service).catch(() => []);
    return list.find((m) => m.value === (ui.prefs.model ?? null))?.label ?? "기본 모델";
  }

  async function advise() {
    const id = ui.lastChat;
    const text = wish.trim();
    if (!text) return;
    if (!id) return ui.say("결과를 받을 대화를 먼저 열어 주세요.", true);
    await act(async () => {
      const guide = await api.extAdvise();
      await api.send({ id, text, service: ui.prefs.service ?? "Claude Code", model: ui.prefs.model ?? null, model_label: await modelLabel(), effort: ui.prefs.effort ?? "자동", files: [], guide, readonly: false });
      wish = "";
      ui.open(id);
    });
  }

  async function checkup() {
    const id = ui.lastChat;
    if (!id) return ui.say("점검 결과를 받을 대화를 먼저 열어 주세요.", true);
    await act(async () => {
      const guide = await api.extCheckup(folder);
      await api.send({ id, text: "스킬·에이전트를 점검해 주세요.", service: ui.prefs.service ?? "Claude Code", model: ui.prefs.model ?? null, model_label: await modelLabel(), effort: ui.prefs.effort ?? "자동", files: [], guide, readonly: true });
      ui.open(id);
    });
  }
</script>

<div class="settings">
  <section class="body">
    <header class="top">
      <h2>{title}</h2>
      <p>{LEAD[ui.settingsPage] ?? ""}</p>
    </header>

    {#if ui.policy && (ui.settingsPage === "general" || ui.settingsPage === "links")}
      <div class="notice" role="note">
        <b>관리자 정책이 적용돼 있어요.</b>
        {#if ui.policy.message}{ui.policy.message}{:else}회사·학교 관리자가 일부 설정을 잠갔어요.{/if}
        잠긴 설정은 바꿀 수 없어요.
      </div>
    {/if}
    {#if ui.settingsPage === "general"}
      <div class="sec">
        <div class="st"><h3>AI 서비스</h3><p>Calcifer 는 이 컴퓨터에 설치한 AI 프로그램으로 일해요.</p></div>
        <button class="btn" type="button" onclick={recheck}><Icon name="refresh" />다시 확인</button>
      </div>
      <div class="card">
        {#each ui.services as sv (sv.id)}
          {@const st = READY[ready[sv.id] ?? "checking"]}
          <div class="r">
            <ServiceIcon kind={svcKey(sv.id)} size={32} />
            <div class="txt">
              <div class="name">{sv.name}{#if sv.id === (ui.prefs.service ?? "Claude Code")}<span class="cur">(지금 쓰는 서비스)</span>{/if}<span class="pill {st[1]}">{#if st[1] === "ok"}<Icon name="check" size={12} />{/if}{st[0]}</span></div>
              {#if ready[sv.id] === "missing" || ready[sv.id] === "logged_out"}
                <ServiceSetup service={sv.id} ready={ready[sv.id]} recheck={false} onready={(r) => (ready[sv.id] = r)} />
              {:else}
                <div class="sub">{ready[sv.id] === "ready" ? "로그인돼 있어요." : "확인하는 중이에요."}</div>
              {/if}
            </div>
          </div>
        {:else}
          <div class="empty">AI 서비스 목록을 불러오지 못했어요. '다시 확인'을 눌러 주세요.</div>
        {/each}
      </div>

      <div class="sec"><div class="st"><h3>새 요청의 기본값</h3><p>입력창 아래에서 바꾸면 여기도 같이 바뀌어요.</p></div></div>
      <div class="card">
        <div class="r">
          <div class="txt"><div class="name">AI 서비스</div></div>
          <select aria-label="기본 AI 서비스" value={ui.prefs.service ?? "Claude Code"}
            onchange={(e) => { ui.setPref("service", e.currentTarget.value as ServiceId); ui.setPref("model", null); }}>
            {#each ui.services as sv}<option value={sv.id}>{sv.name}</option>{/each}
          </select>
        </div>
        <div class="r">
          <div class="txt"><div class="name">모델</div></div>
          <select aria-label="기본 모델" value={ui.prefs.model ?? ""} onchange={(e) => ui.setPref("model", e.currentTarget.value || null)}>
            {#each models as m}<option value={m.value ?? ""}>{m.label}</option>{/each}
          </select>
        </div>
        <div class="r">
          <div class="txt"><div class="name">생각할 시간</div><div class="sub">길수록 답이 꼼꼼하지만 느리고 사용량이 늘어요.</div></div>
          <select aria-label="기본 생각할 시간" value={ui.prefs.effort ?? "자동"} onchange={(e) => ui.setPref("effort", e.currentTarget.value)}>
            {#each ui.efforts as f}<option value={f}>{f}</option>{/each}
          </select>
        </div>
      </div>

      <div class="sec"><div class="st"><h3>확인 방식</h3></div></div>
      <div class="card" id="confirm-mode">
        <div class="r">
          <div class="txt">
            <div class="name">파일을 바꾸기 전에</div>
            <!-- 고르기 전에 무엇이 되는지 보여 준다(이슈 149) -->
            <div class="sub" id="confirm-desc">
              <div class:picked={mode === "careful"}><b>꼼꼼히</b>: 바꾸기 전에 계획을 보여 드리고, '변경 시작'을 누르면 바꿔요.</div>
              <div class:picked={mode === "trust"}><b>믿고 맡기기</b>: 계획 확인 없이 바로 바꿔요. 잘못 바뀌면 끝난 뒤 '변경 되돌리기'로 돌려요(마지막 변경만). 지울 파일이 있거나 되돌릴 수 없을 때는 물어요.</div>
            </div>
          </div>
          <div class="seg" role="radiogroup" aria-label="확인 방식" aria-describedby="confirm-desc">
            {#each [["careful", "꼼꼼히"], ["trust", "믿고 맡기기"]] as [v, l]}
              <button type="button" role="radio" aria-checked={mode === v} class:on={mode === v}
                onclick={() => ui.setPref("confirm", v as "careful" | "trust")}>{l}</button>
            {/each}
          </div>
        </div>
      </div>

      <div class="sec"><div class="st"><h3>알림</h3></div></div>
      <div class="card">
        <div class="r">
          <div class="txt">
            <div class="name">답이 끝나면 알림</div>
            <div class="sub">Calcifer 창을 보고 있지 않을 때 답이 오거나 실패하면 컴퓨터 알림으로 알려 드려요.</div>
          </div>
          <Switch label="답이 끝나면 알림" checked={ui.prefs.notify_done ?? true} onchange={(v) => ui.setPref("notify_done", v)} />
        </div>
        <div class="r">
          <div class="txt">
            <div class="name">확인이 필요하면 알림</div>
            <div class="sub">'변경 시작'을 눌러 주셔야 AI 가 이어서 일해요. 그때 알려 드려요.</div>
          </div>
          <Switch label="확인이 필요하면 알림" checked={ui.prefs.notify_ask ?? true} onchange={(v) => ui.setPref("notify_ask", v)} />
        </div>
        <div class="r">
          <div class="txt">
            <div class="name">알림에 대화 이름 보이기</div>
            <div class="sub">대화 이름은 처음 보낸 요청 글이라 잠금 화면에도 보일 수 있어요. 끄면 'Calcifer'로만 알려 드려요.</div>
          </div>
          <Switch label="알림에 대화 이름 보이기" checked={ui.prefs.notify_name ?? true} onchange={(v) => ui.setPref("notify_name", v)} />
        </div>
        <div class="r">
          <div class="txt">
            <div class="name">알림이 오는지 보기</div>
            <div class="sub">알림이 안 오면 시스템 설정의 알림에서 Calcifer 를 허용해 주세요. 알림을 누르면 그 대화가 열려요.</div>
          </div>
          <button class="btn" type="button" onclick={() => act(() => api.notifyTest(), "시험 알림을 보냈어요.")}>시험 알림 보내기</button>
        </div>
      </div>

      <div class="sec"><div class="st"><h3>스킬·에이전트</h3></div></div>
      <div class="card">
        <div class="r">
          <div class="txt">
            <div class="name">스킬·에이전트 쓰기</div>
            <div class="sub">컴퓨터와 이 폴더에 깔린 스킬·에이전트를 AI 가 골라 써요.</div>
          </div>
          <Switch label="스킬·에이전트 쓰기" checked={ui.prefs.extensions ?? true} disabled={ui.policy?.extensions != null} onchange={(v) => ui.setPref("extensions", v)} />
        </div>
      </div>

      <div class="sec"><div class="st"><h3>창을 닫을 때</h3><p>오래 걸리는 일을 맡기고 창을 닫아도 멈추지 않게 해요.</p></div></div>
      <div class="card">
        <div class="r wrap">
          <span class="ibox"><Icon name="window" size={18} /></span>
          <div class="txt"><div class="name">창을 닫으면</div><div class="sub">{CLOSE_SUB[ui.prefs.close_mode ?? "auto"]}</div></div>
          <div class="seg" role="radiogroup" aria-label="창을 닫으면">
            {#each [["auto", "일할 때만 남기"], ["tray", "늘 남기"], ["quit", "바로 끝내기"]] as [v, l]}
              <button type="button" role="radio" aria-checked={(ui.prefs.close_mode ?? "auto") === v} class:on={(ui.prefs.close_mode ?? "auto") === v}
                onclick={() => ui.setPref("close_mode", v as "auto" | "tray" | "quit")}>{l}</button>
            {/each}
          </div>
        </div>
        <div class="r">
          <span class="ibox"><Icon name="moon" size={18} /></span>
          <div class="txt">
            <div class="name">일하는 동안 잠들지 않기</div>
            <div class="sub">AI 가 일하는 동안 컴퓨터가 잠자기에 들어가지 않게 해요. 화면은 꺼져도 돼요. 노트북 덮개를 닫으면 잠드니 열어 두세요.</div>
          </div>
          <Switch label="일하는 동안 잠들지 않기" checked={ui.prefs.keep_awake ?? true} onchange={(v) => ui.setPref("keep_awake", v)} />
        </div>
        <div class="r">
          <span class="ibox"><Icon name="keyboard" size={18} /></span>
          <div class="txt">
            <div class="name">어디서나 Calcifer 부르기</div>
            <div class="sub">다른 앱을 쓰다가도 {isMac ? "⌘ Shift Space" : "Ctrl+Shift+Space"} 를 누르면 Calcifer 가 앞으로 와서 입력창에 바로 적을 수 있어요. 다른 앱이 같은 단축키를 쓰면 켜지지 않아요.</div>
          </div>
          <Switch label="어디서나 Calcifer 부르기" checked={ui.prefs.quick_key ?? false} onchange={(v) => ui.setPref("quick_key", v)} />
        </div>
      </div>

      <div class="sec"><div class="st"><h3>웹 검색</h3></div></div>
      <div class="card" id="web-search">
        <div class="r">
          <div class="txt">
            <div class="name">질문에 답할 때 웹에서 찾아보기</div>
            <div class="sub">최신 정보가 필요하면 AI 가 웹을 검색하고 답 끝에 출처 링크를 달아요. 검색어는 검색 서비스로 보내지고 작업 내역에 보여요. 파일을 바꾸는 단계에서는 찾지 않아요.</div>
          </div>
          <Switch label="질문에 답할 때 웹에서 찾아보기" checked={ui.prefs.web ?? true} disabled={ui.policy?.web != null} onchange={(v) => ui.setPref("web", v)} />
        </div>
      </div>

      <div class="sec"><div class="st"><h3>웹사이트 대신 조작</h3></div></div>
      <div class="card" id="browse">
        <div class="r">
          <div class="txt">
            <div class="name">허락한 사이트에서 AI 가 대신 눌러 보기</div>
            <div class="sub">여기 더한 사이트만 AI 가 새 브라우저 창으로 열어 읽어요. 누르기·입력은 계획을 확인해 주신 뒤에만 해요. 평소 쓰는 브라우저의 로그인은 쓰지 않아요. 컴퓨터에 Chrome 과 Node.js 가 있어야 해요.</div>
          </div>
        </div>
        <form class="r add" onsubmit={(e) => { e.preventDefault(); addSite(); }}>
          <input bind:value={siteText} placeholder="예: naver.com" aria-label="허락할 사이트" maxlength="200" spellcheck="false" />
          <button class="btn" type="submit" disabled={!siteText.trim()}><Icon name="plus" />허락하기</button>
        </form>
        {#each browseSites as site (site)}
          <div class="r">
            <span class="grow site">{site}</span>
            <button class="btn ghost" type="button" aria-label="{site} 허락 거두기" onclick={() => ui.setPref("browse_sites", browseSites.filter((x) => x !== site))}>거두기</button>
          </div>
        {/each}
      </div>

      <div class="sec"><div class="st"><h3>휴대폰으로 확인하기</h3></div></div>
      <div class="card" id="phone-approve">
        <div class="r">
          <div class="txt">
            <div class="name">자리를 비워도 휴대폰에서 변경 시작·그대로 두기</div>
            <div class="sub">켜면 같은 와이파이의 휴대폰 브라우저로 여는 주소가 생겨요. 확인을 기다리는 계획이 보이고, 열어 둔 동안 새 요청이 오면 진동으로 알려요. 지울 파일과 명령 실행은 컴퓨터에서만 허락할 수 있어요.</div>
            {#if phoneUrl}
              <code class="site">{phoneUrl}</code>
              <div class="sub warn">같은 와이파이에서 이 주소를 아는 사람도 누를 수 있어요. 다 쓰셨으면 꺼 주세요. 앱을 끄면 함께 꺼져요.</div>
            {/if}
          </div>
          {#if phoneUrl}
            <button class="btn" type="button" onclick={() => phoneUrl && copyText(phoneUrl, "주소를 복사했어요. 휴대폰으로 보내 열어 주세요.")}>주소 복사</button>
            <button class="btn ghost" type="button" onclick={phoneOff}>끄기</button>
          {:else}
            <button class="btn" type="button" disabled={phoneBusy} onclick={phoneOn}>{phoneBusy ? "켜는 중" : "켜기"}</button>
          {/if}
        </div>
      </div>

    {:else if ui.settingsPage === "screen"}
      <div class="card">
        <div class="r">
          <span class="ibox"><Icon name="brush" size={18} /></span>
          <div class="txt"><div class="name">테마</div><div class="sub">밝게·어둡게 중 고르거나 컴퓨터 설정을 따라가요.</div></div>
          <div class="seg" role="radiogroup" aria-label="테마">
            {#each [["system", "컴퓨터 설정"], ["light", "밝게"], ["dark", "어둡게"]] as [v, l]}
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
          <div class="txt"><div class="name">일하는 동안 불씨 친구 보이기</div><div class="sub">AI 가 일하는 동안 작은 불씨가 움직여 지금 상태를 보여 줘요. 끄면 동그라미 표시만 보여요.</div></div>
          <Switch label="일하는 동안 불씨 친구 보이기" checked={ui.prefs.buddy ?? true} onchange={(v) => ui.setPref("buddy", v)} />
        </div>
        <div class="r">
          <span class="ibox"><Icon name="panel" size={18} /></span>
          <div class="txt"><div class="name">파일 패널 열어 두기</div><div class="sub">대화 오른쪽에 폴더의 파일과 바뀐 파일을 보여요. 창이 좁으면 저절로 접혀요.</div></div>
          <Switch label="파일 패널 열어 두기" checked={ui.prefs.files_open ?? true} onchange={(v) => ui.setPref("files_open", v)} />
        </div>
      </div>

    {:else if ui.settingsPage === "usage"}
      <div class="card">
        <div class="r">
          <span class="ibox"><Icon name="refresh" size={18} /></span>
          <div class="txt">
            <div class="name">사용량 저절로 새로 받기</div>
            <div class="sub">요청할 때마다 값이 바로 바뀌어요. 켜 두면 15분 넘게 요청이 없을 때 가장 작은 모델로 짧은 요청을 보내 새로 받아요(사용량을 아주 조금 써요).</div>
          </div>
          <Switch label="사용량 저절로 새로 받기" checked={ui.prefs.usage_auto ?? true} onchange={(v) => ui.setPref("usage_auto", v)} />
        </div>
      </div>
      {#each ui.services as sv (sv.id)}
        {@const lim = ui.limits.find((l) => l.service === svcKey(sv.id))}
        <div class="sec">
          <div class="st">
            <h3 class="withicon"><ServiceIcon kind={svcKey(sv.id)} size={22} />{sv.name}</h3>
            <p>
              {#if lim}{ago(lim.at, Math.round(now))}에 받은 값이에요.
              {:else if ready[sv.id] === "missing"}설치되어 있지 않아요.
              {:else if ready[sv.id] === "logged_out"}로그인하면 사용량을 받을 수 있어요.
              {:else}아직 확인하지 않았어요. 이 서비스로 요청하거나 '지금 확인'을 누르면 보여요.{/if}
            </p>
          </div>
          <button class="btn" type="button" disabled={!!ui.refreshingUsage || ready[sv.id] !== "ready"} onclick={() => ui.refreshUsage(sv.id)}>
            <Icon name="refresh" />{ui.refreshingUsage === sv.id ? "확인하는 중" : "지금 확인"}
          </button>
        </div>
        <div class="card">
          {#each lim?.windows ?? [] as w (w.name)}
            <div class="r">
              <div class="txt"><div class="name">{w.name}</div>{#if w.resets_at}<div class="sub">{left(w.resets_at)}</div>{/if}</div>
              <div class="meter">
                <div class="bar" role="meter" aria-label="{sv.name} {w.name} 사용" aria-valuenow={Math.round(w.used)} aria-valuemin="0" aria-valuemax="100">
                  <i style="width:{Math.min(100, w.used)}%" class:warn={w.used >= 80}></i>
                </div>
                <b>{Math.round(w.used)}%</b>
              </div>
            </div>
          {:else}
            <div class="empty">{ready[sv.id] === "ready" ? "'지금 확인'은 가장 작은 모델로 짧은 요청을 한 번 보내 확인해요." : "이 서비스를 쓸 수 있게 되면 여기에 사용량이 보여요."}</div>
          {/each}
        </div>
        {@const key = keys.find((k) => k.service === sv.id)}
        {#if key?.supported}
          <div class="card pad keybox">
            <div class="txt"><div class="name">회사 키(API 키)</div>
              <div class="sub">{key.tail ? `끝이 ${key.tail} 인 키로 쓰는 중이에요. 요금은 요금제 대신 이 키의 계정으로 나가요.` : "회사·팀에서 받은 키가 있으면 넣어요. 넣으면 요금은 로그인한 요금제 대신 그 키의 계정으로 나가요."}</div>
            </div>
            <form class="keyrow" onsubmit={(e) => { e.preventDefault(); if (keyText[sv.id]?.trim()) saveKey(sv.id, keyText[sv.id]); }}>
              <input type="password" autocomplete="off" spellcheck="false" placeholder="sk-ant-로 시작하는 키" aria-label="{sv.name} 회사 키" bind:value={keyText[sv.id]} />
              <button class="btn" type="submit" disabled={!keyText[sv.id]?.trim()}>{key.tail ? "바꾸기" : "넣기"}</button>
              {#if key.tail}<button class="btn ghost" type="button" onclick={() => saveKey(sv.id, null)}>지우기</button>{/if}
            </form>
          </div>
        {/if}
      {/each}

    {:else if ui.settingsPage === "memory"}
      {#if !memory}
        <div class="card"><div class="empty">불러오는 중이에요.</div></div>
      {:else}
        {#if memory.notice}<div class="notice">{memory.notice}</div>{/if}
        <div class="card">
          <div class="r">
            <span class="ibox"><Icon name="memory" size={18} /></span>
            <div class="txt"><div class="name">취향 기억하기</div><div class="sub">켜 두면 같은 폴더의 지난 대화 중 관련 있는 것도 찾아 참고해요. 끄면 기억한 것을 AI 에 보내지 않고 새로 기억하지도 않아요.</div></div>
            <Switch label="취향 기억하기" checked={memory.on} onchange={(v) => act(async () => { await api.memoryTurn(v); await loadMemory(); })} />
          </div>
        </div>
        <div class="sec">
          <div class="st"><h3>기억한 취향 <span class="count">{memory.items.length}</span></h3></div>
          {#if memory.items.length}
            <button class="btn ghost" type="button" onclick={async () => { if (await ui.ask("기억한 취향을 모두 지울까요? 되돌릴 수 없어요.", "모두 지우기", "그만두기")) act(async () => { await api.memoryClear(); await loadMemory(); }); }}>모두 지우기</button>
          {/if}
        </div>
        <div class="card">
          <form class="r add" onsubmit={(e) => { e.preventDefault(); addMemory(); }}>
            <input bind:value={memText} placeholder="예: 답은 표보다 목록으로 짧게" aria-label="기억할 취향" maxlength="200" />
            <button class="btn" type="submit" disabled={!memText.trim()}><Icon name="plus" />더하기</button>
          </form>
          {#each memory.items as it, i (it.at + it.text)}
            <div class="r">
              {#if editing === i}
                <input class="grow" bind:value={editText} aria-label="기억 고치기" onkeydown={(e) => { if (e.key === "Enter" && !e.isComposing && e.keyCode !== 229 && editText.trim()) saveEdit(i); if (e.key === "Escape") editing = null; }} />
                <button class="btn" type="button" onclick={() => saveEdit(i)}>저장</button>
                <button class="btn ghost" type="button" onclick={() => (editing = null)}>취소</button>
              {:else}
                <div class="txt"><div class="name plain">{it.text}</div><div class="sub">{it.by === "me" ? "직접 적음" : "대화에서 기억함"}{#if it.folder}<br /><span title={it.folder}>'{it.folder.split(/[\\/]/).filter(Boolean).at(-1)}' 폴더에서만</span>{/if}</div></div>
                <button class="ib" type="button" aria-label="고치기" title="고치기" onclick={() => { editing = i; editText = it.text; }}><Icon name="edit" /></button>
                <button class="ib danger" type="button" aria-label="지우기" title="지우기" onclick={() => act(async () => { await api.memoryRemove(i); await loadMemory(); })}><Icon name="trash" /></button>
              {/if}
            </div>
          {:else}
            <div class="empty">아직 기억한 취향이 없어요.</div>
          {/each}
        </div>
      {/if}

    {:else if ui.settingsPage === "links"}
      {#if ui.policy?.connections === false}
        <div class="notice">관리자 정책으로 도구 연결을 쓸 수 없어요. 더해 둔 연결도 AI 에게 넘기지 않아요.</div>
      {/if}
      <div class="sec"><div class="st"><h3>자주 쓰는 연결</h3><p>눌러서 더한 뒤 토큰만 넣으면 돼요. 읽기 도구는 그냥 쓰고, 바꾸는 도구는 확인한 뒤에만 써요.</p></div></div>
      <div class="cards">
        {#each LINK_CARDS as c (c.name)}
          {@const have = links.some((l) => l.name === c.name)}
          <div class="lcard">
            <div class="name">{c.title}</div>
            <p>{c.what}</p>
            <p class="sub">열쇠: {c.key}</p>
            <button class="btn" type="button" disabled={have || ui.policy?.connections === false} onclick={() => addCard(c)}>{have ? "더해 둠" : "더하기"}</button>
          </div>
        {/each}
      </div>
      <div class="sec">
        <div class="st"><h3>연결 더하기</h3><p>서비스 안내에 있는 연결 설정(JSON)이나 명령 줄을 그대로 붙여 넣어 주세요.</p></div>
        <button class="btn" type="button" onclick={importLinks}><Icon name="download" />Claude Code 에서 가져오기</button>
      </div>
      <div class="card pad">
        <textarea bind:value={linkText} rows="3" placeholder={'{"mcpServers": { … }}'} aria-label="연결 설정"></textarea>
        <div class="end"><button class="btn primary" type="button" disabled={!linkText.trim()} onclick={addLink}><Icon name="plus" />연결 더하기</button></div>
      </div>
      <div class="sec"><div class="st"><h3>연결한 도구 <span class="count">{links.length}</span></h3><p>바꾼 연결은 새 요청부터 써요.</p></div></div>
      <div class="card">
        {#each links as l (l.name)}
          <div class="r top" class:off={!l.enabled}>
            <span class="ibox"><Icon name={l.kind === "http" ? "globe" : "terminal"} size={18} /></span>
            <div class="txt">
              <div class="name">
                {l.name}
                {#if l.missing.length}<span class="pill bad">채울 칸 있음</span>
                {:else if l.needs_ok}<span class="pill bad">연결 확인 전에는 쓰지 않아요</span>
                {:else if l.tools.length}<span class="pill ok"><Icon name="check" size={12} />도구 {l.tools.length}개</span>
                {:else}<span class="pill plain">확인 전</span>{/if}
              </div>
              <code class="mono">{l.summary}</code>
              {#each l.missing as m}
                {@const k = `${l.name}/${m.place}/${m.key}`}
                <form class="fill" onsubmit={(e) => { e.preventDefault(); fill(l, m.place, m.key); }}>
                  <Icon name="key" />
                  <input type={m.path ? "text" : "password"} bind:value={fills[k]} placeholder={m.label} aria-label={m.label} autocomplete="off" />
                  <button class="btn" type="submit" disabled={!fills[k]?.trim()}>저장</button>
                </form>
              {/each}
              {#if l.tools.length}
                <details class="modes">
                  <summary>도구마다 쓰는 방식</summary>
                  {#each l.tools as t (t.name)}
                    <label class="mode">
                      <span class="tname"><code>{t.name}</code>{#if t.description}<small>{t.description}</small>{/if}</span>
                      <select aria-label="{l.name} {t.name} 쓰는 방식" value={l.modes?.[t.name] ?? (t.read_only ? "auto" : "ask")}
                        onchange={(e) => act(async () => { await api.linkMode(l.name, t.name, (e.currentTarget as HTMLSelectElement).value as ToolMode); await loadLinks(); })}>
                        {#each MODES as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
                      </select>
                    </label>
                  {/each}
                </details>
              {/if}
            </div>
            <div class="acts">
            {#if l.login}
              {#if logging === l.name}
                <button class="btn" type="button" onclick={() => api.linkLoginCancel()}>로그인 그만두기</button>
              {:else}
                {#each ui.services.filter((x) => x.id === "Claude Code" || l.transport !== "sse") as sv (sv.id)}
                  <button class="btn" type="button" disabled={!!logging} title="{sv.name} 로 브라우저 로그인" onclick={() => login(l, sv.id, sv.name)}>
                    브라우저로 로그인{ui.services.length > 1 ? ` (${sv.name})` : ""}
                  </button>
                {/each}
              {/if}
            {/if}
            <button class="btn" type="button" disabled={probing === l.name || l.missing.length > 0} onclick={() => probe(l)}>
              <Icon name="refresh" />{probing === l.name ? "확인하는 중" : "연결 확인"}
            </button>
            <Switch label="{l.name} 켜기" checked={l.enabled} onchange={(v) => act(async () => { await api.linkEnable(l.name, v); await loadLinks(); })} />
            <button class="ib danger" type="button" aria-label="{l.name} 지우기" title="지우기" onclick={async () => { if (await ui.ask(`'${l.name}' 연결을 지울까요?`, "지우기", "그만두기")) act(async () => { await api.linkRemove(l.name); await loadLinks(); }); }}><Icon name="trash" /></button>
            </div>
          </div>
        {:else}
          <div class="empty">아직 연결한 도구가 없어요.</div>
        {/each}
      </div>

    {:else if ui.settingsPage === "extensions"}
      {#if !(ui.prefs.extensions ?? true)}
        <div class="notice">지금은 꺼져 있어요. '일반'에서 '스킬·에이전트 쓰기'를 켜야 AI 가 써요.</div>
      {/if}
      <div class="sec"><div class="st"><h3>새로 만들기</h3><p>자주 하는 일을 적으면 AI 가 스킬·에이전트·도구 연결 중 맞는 것을 추천하고, 계획을 확인받은 뒤 지금 보는 대화의 폴더에 만들어요.</p></div></div>
      <div class="card pad">
        <textarea bind:value={wish} rows="2" placeholder="예: 매주 매출 엑셀을 정리해서 요약 보고서를 만들어요" aria-label="자주 하는 일"></textarea>
        <div class="end"><button class="btn primary" type="button" disabled={!wish.trim() || !ui.lastChat} onclick={advise}><Icon name="extensions" />추천받기</button></div>
      </div>
      <div class="sec">
        <div class="st"><h3>스킬 모음</h3><p>자주 하는 일을 위한 스킬이에요. 미리 보고 더하면 모든 폴더에서 써요. 이미 있는 것은 덮어쓰지 않아요.</p></div>
        {#if shelf.some((x) => !x.installed)}
          <button class="btn" type="button" onclick={() => addSkills(shelf.filter((x) => !x.installed).map((x) => x.name))}><Icon name="plus" />이 꾸러미 모두 더하기</button>
        {/if}
      </div>
      <div class="roles" role="tablist" aria-label="직무별 꾸러미">
        {#each roles as r (r)}
          <button type="button" role="tab" class="role" aria-selected={(role || roles[0]) === r} onclick={() => (role = r)}>{r}</button>
        {/each}
      </div>
      <div class="card">
        {#each shelf as it (it.name)}
          <div class="r top">
            <span class="ibox"><Icon name="extensions" size={18} /></span>
            <div class="txt">
              <div class="name">{it.title}{#if it.installed}<span class="pill ok"><Icon name="check" size={12} />더함</span>{/if}</div>
              <div class="sub">{it.summary}</div>
              <div class="sub">이렇게 불러요: <code>{it.example}</code></div>
              <details class="peek"><summary>미리 보기</summary><pre>{it.body}</pre></details>
            </div>
            <div class="acts">
              {#if !it.installed}<button class="btn" type="button" aria-label="{it.title} 더하기" onclick={() => addSkills([it.name])}>더하기</button>{/if}
            </div>
          </div>
        {/each}
      </div>
      {#if ext?.unread.length}<div class="notice">읽지 못한 폴더가 있어요: {ext.unread.join(", ")}</div>{/if}
      <div class="sec">
        <div class="st"><h3>찾은 스킬·에이전트 <span class="count">{ext?.items.length ?? 0}</span></h3><p>컴퓨터 전체와 지금 보는 대화의 폴더에서 찾았어요.</p></div>
        <button class="btn" type="button" onclick={() => (ui.packing = { id: ui.lastChat ?? null })}>팀 꾸러미·스킬 나누기</button>
        <button class="btn" type="button" onclick={checkup}><Icon name="extensions" />대화에서 점검받기</button>
      </div>
      <div class="card">
        {#each ext?.items ?? [] as it (it.path)}
          <div class="r top" class:off={!it.on}>
            <span class="ibox"><Icon name={it.kind === "에이전트" ? "bot" : "extensions"} size={18} /></span>
            <div class="txt">
              <div class="name">{it.name}<span class="pill plain">{it.kind}</span><span class="pill plain">{it.scope}</span></div>
              <div class="sub">{it.description || "설명이 없어요. 언제 쓰는지 적어 두면 AI 가 더 잘 골라요."}</div>
              {#each it.problems as p}<div class="sub warn"><Icon name="warn" size={13} />{p}</div>{/each}
            </div>
            <div class="acts">
            {#if !it.linked}
              <Switch label="{it.name} 켜기" checked={it.on} onchange={() => act(async () => { await api.extToggle(folder, it.path); await loadExt(); })} />
              <button class="ib danger" type="button" aria-label="{it.name} 휴지통으로" title="휴지통으로" onclick={async () => { if (await ui.ask(`'${it.name}' 을 휴지통으로 옮길까요?`, "휴지통으로", "그만두기")) act(async () => { await api.extTrash(folder, it.path); await loadExt(); }); }}><Icon name="trash" /></button>
            {:else}
              <span class="pill plain">다른 곳에서 연결해 둔 것이라 여기서 바꿀 수 없어요</span>
            {/if}
            </div>
          </div>
        {:else}
          <div class="empty">찾은 스킬·에이전트가 없어요.</div>
        {/each}
      </div>

    {:else if ui.settingsPage === "about"}
      <div class="card">
        <div class="r">
          <span class="ibox"><Icon name="about" size={18} /></span>
          <div class="txt">
            <div class="name">Calcifer {ui.version}{#if !ui.update}<span class="pill ok"><Icon name="check" size={12} />최신</span>{/if}</div>
            <div class="sub">{ui.update ? (ui.canInstall ? `새 버전 ${ui.update.version} 이 나왔어요. 받아서 확인한 뒤 앱을 다시 켜요.` : `새 버전 ${ui.update.version} 이 나왔어요.`) : "새 버전은 하루에 한 번 확인해요."}</div>
          </div>
          {#if ui.update}
            <button class="btn primary" type="button" disabled={ui.installing !== null} onclick={() => ui.openUpdate()}>
              <Icon name="download" />{ui.installing === null ? (ui.canInstall ? "업데이트하고 다시 켜기" : "새 버전 받기") : ui.installing < 0 ? "받는 중" : `받는 중 ${ui.installing}%`}
            </button>
          {:else}
            <button class="btn" type="button" disabled={checking} onclick={checkUpdate}><Icon name="refresh" />{checking ? "확인하는 중" : "지금 확인"}</button>
          {/if}
        </div>
        <div class="r">
          <span class="ibox"><Icon name="folder" size={18} /></span>
          <div class="txt"><div class="name">기록 폴더</div><div class="sub">대화 기록·기억·연결 설정은 이 컴퓨터의 이 폴더에만 저장돼요.</div><code class="mono">{dataDir ?? ""}</code></div>
        </div>
      </div>
      <div class="sec"><div class="st"><h3>문제 알리기</h3><p>무슨 일이 있었는지 적으면 앱 버전·운영체제·최근 오류 알림을 붙인 글을 만들어요. 보내기 전에 글을 다 볼 수 있고, 경로의 사용자 이름은 가려요.</p></div></div>
      <div class="card report">
        <textarea bind:value={what} rows="3" placeholder="예: 보내기를 눌렀는데 답이 오지 않아요" aria-label="무슨 일이 있었나요"></textarea>
        <details class="peek"><summary>보낼 글 보기</summary><pre>{report}</pre></details>
        <div class="acts">
          <button class="btn" type="button" onclick={() => copyText(report, "알림 글을 복사했어요.")}>글 복사</button>
          <button class="btn primary" type="button" onclick={sendReport}>GitHub 에 알리기</button>
        </div>
        <p class="sub">GitHub 에 알리면 글을 복사한 뒤 새 이슈 페이지를 열어요. 붙여 넣고 올리면 누구나 볼 수 있으니 비밀값은 지워 주세요.</p>
      </div>
      <div class="sec"><div class="st"><h3>Calcifer 가 일하는 순서</h3></div></div>
      <ol class="card steps">
        {#each WORKFLOW as [head, text], i}
          <li class="r"><span class="no" aria-hidden="true">{i + 1}</span><div class="txt"><div class="name">{head}</div><div class="sub">{text}</div></div></li>
        {/each}
      </ol>
      <div class="sec"><div class="st"><h3>단축키</h3></div></div>
      <div class="card">
        {#each [["보내기", ["Enter"]], ["줄 바꾸기", ["Shift", "Enter"]], ["새 대화", ["⌘", "N"]], ["탭 닫기", ["⌘", "W"]], ["설정 열기", ["⌘", ","]]] as [what, keys]}
          <div class="r slim"><div class="txt"><div class="name plain">{what}</div></div><span class="keys">{#each keys as k}<kbd>{k}</kbd>{/each}</span></div>
        {/each}
      </div>
    {/if}
  </section>
</div>

<style>
  .settings { flex: 1; display: flex; min-height: 0; overflow-y: auto; }
  .body { flex: 1; padding: 36px 44px 56px; max-width: 820px; display: flex; flex-direction: column; gap: 12px; word-break: keep-all; }
  .top { margin-bottom: 14px; }
  .top h2 { margin: 0; font-size: var(--fs-title); font-weight: 700; }
  .top p { margin: 6px 0 0; color: var(--text-2); text-wrap: pretty; }

  .sec { display: flex; align-items: flex-end; gap: 16px; margin-top: 18px; flex-wrap: wrap; }
  .sec:first-of-type { margin-top: 0; }
  .st { flex: 1 1 280px; min-width: 0; }
  .st h3 { margin: 0; font-size: var(--fs-section); font-weight: 600; display: flex; align-items: center; gap: 8px; }
  .st p { margin: 3px 0 0; color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; }
  .steps { list-style: none; margin: 0; padding: 0; }
  .steps .no {
    width: 24px; height: 24px; flex: none; border-radius: 999px; display: grid; place-items: center;
    background: var(--surface-selected); color: var(--text-2); font-size: var(--fs-small); font-weight: 600;
  }
  .count { font-size: var(--fs-tiny); font-weight: 600; color: var(--text-2); border: 1px solid var(--border); border-radius: 999px; padding: 1px 8px; }

  .card { border: 1px solid var(--border); border-radius: var(--r-xl); background: var(--surface); padding: 0 20px; }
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

  .pill {
    display: inline-flex; align-items: center; gap: 3px; font-size: var(--fs-tiny); font-weight: 600; line-height: 1;
    padding: 4px 8px; border-radius: 999px; border: 1px solid var(--border); color: var(--text-2); background: var(--bg); white-space: nowrap;
  }
  .pill.ok { color: var(--success); background: var(--success-soft); border-color: color-mix(in srgb, var(--success) 30%, transparent); }
  .pill.bad { color: var(--danger); background: color-mix(in srgb, var(--danger) 10%, var(--surface)); border-color: color-mix(in srgb, var(--danger) 35%, transparent); }

  .meter { flex: none; display: flex; align-items: center; gap: 12px; }
  .meter b { width: 44px; text-align: right; font-variant-numeric: tabular-nums; }
  .bar { width: 160px; height: 6px; border-radius: 3px; background: var(--surface-hover); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--success); border-radius: 3px; }
  .bar i.warn { background: var(--accent); }

  .empty { color: var(--text-3); padding: 18px 0; font-size: var(--fs-small); text-wrap: pretty; }
  .notice { padding: 12px 16px; border: 1px solid var(--accent); border-radius: var(--r-lg); background: var(--accent-soft); font-size: var(--fs-small); }

  select {
    flex: none; font: inherit; font-size: var(--fs-small); color: var(--text-1); padding: 7px 10px; min-width: 180px;
    border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--surface); cursor: pointer;
  }
  input, textarea {
    font: inherit; padding: 8px 12px; border: 1px solid var(--border-strong); border-radius: var(--r-md);
    background: var(--surface); color: var(--text-1); min-width: 0;
  }
  textarea { resize: vertical; font: var(--fs-small)/1.5 "SF Mono", Menlo, monospace; }
  .add input, .r .grow { flex: 1 1 auto; }
  .site { overflow-wrap: anywhere; min-width: 5em; }
  .fill { display: flex; align-items: center; gap: 8px; margin-top: 6px; color: var(--text-3); }
  .fill input { flex: 1 1 auto; }
  .end { display: flex; justify-content: flex-end; }
  .roles { display: flex; flex-wrap: wrap; gap: 6px; margin: 0 0 10px; }
  .role { border: 1px solid var(--border); background: var(--surface); color: var(--text-2); border-radius: var(--r-xl); padding: 4px 12px; font: inherit; font-size: var(--fs-small); cursor: pointer; }
  .role[aria-selected="true"] { background: var(--surface-selected); color: var(--text-1); border-color: var(--border-strong); }
  .peek { margin-top: 6px; }
  .report { padding: 12px 20px; display: flex; flex-direction: column; gap: 8px; }
  .report textarea { font: inherit; font-size: var(--fs-small); color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 7px 9px; resize: vertical; }
  .report .acts { justify-content: flex-end; }
  .report .sub { margin: 0; color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; }
  .peek summary { cursor: pointer; color: var(--text-2); font-size: var(--fs-small); }
  .peek pre { margin: 6px 0 0; padding: 8px 10px; max-height: 240px; overflow: auto; white-space: pre-wrap; border-radius: var(--r-sm); background: var(--surface-hover); font: var(--fs-tiny)/1.5 "SF Mono", Menlo, Consolas, monospace; color: var(--text-1); }
  .txt code { font: var(--fs-tiny)/1.4 "SF Mono", Menlo, Consolas, monospace; overflow-wrap: anywhere; }
  .keybox { margin-top: 8px; }
  .keyrow { display: flex; gap: 8px; flex-wrap: wrap; }
  .keyrow input { flex: 1 1 14em; min-width: 0; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(16em, 1fr)); gap: 10px; }
  .lcard { border: 1px solid var(--border); border-radius: var(--r-lg); background: var(--surface); padding: 12px 14px; display: flex; flex-direction: column; gap: 6px; word-break: keep-all; }
  .lcard p { margin: 0; font-size: var(--fs-small); color: var(--text-2); }
  .lcard .sub { font-size: var(--fs-tiny); color: var(--text-3); }
  .lcard .btn { align-self: flex-start; }
  .modes { margin-top: 6px; font-size: var(--fs-small); }
  .modes summary { cursor: pointer; color: var(--text-2); }
  .mode { display: flex; gap: 8px; align-items: center; padding: 4px 0; }
  .tname { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .tname code { overflow-wrap: anywhere; }
  .tname small { color: var(--text-3); font-size: var(--fs-tiny); }

  #confirm-desc { display: block; }
  #confirm-desc > div { color: var(--text-3); }
  #confirm-desc > div.picked { color: var(--text-2); }
  #confirm-desc > div + div { margin-top: 4px; }
  .seg { flex: none; display: flex; border: 1px solid var(--border); border-radius: var(--r-md); overflow: hidden; }
  .seg button { border: 0; background: none; padding: 7px 12px; cursor: pointer; color: var(--text-2); font-size: var(--fs-small); }
  .seg button + button { border-left: 1px solid var(--border); }
  .seg button.on { background: var(--primary); color: var(--text-on-primary); }

  .btn {
    flex: none; display: inline-flex; align-items: center; gap: 6px; font-weight: 500; font-size: var(--fs-small); color: var(--text-1);
    background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--r-md); padding: 7px 12px; cursor: pointer; white-space: nowrap;
  }
  .btn:hover { background: var(--surface-hover); }
  .btn.ghost { border-color: transparent; color: var(--text-2); }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn.primary:hover { background: var(--primary-hover); }
  .btn:disabled { opacity: .5; cursor: default; }
  .ib {
    flex: none; width: 32px; height: 32px; display: grid; place-items: center; border: 0; border-radius: var(--r-md);
    background: none; color: var(--text-3); cursor: pointer;
  }
  .ib:hover { background: var(--surface-hover); color: var(--text-1); }
  .ib.danger:hover { color: var(--danger); }
  .btn:focus-visible, .ib:focus-visible, .seg button:focus-visible, select:focus-visible, input:focus-visible, textarea:focus-visible {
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
</style>
