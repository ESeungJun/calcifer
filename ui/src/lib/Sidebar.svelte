<script lang="ts">
  import Caret from "./Caret.svelte";
  // 왼쪽: 새 대화, 대화 검색, 폴더별 대화 묶음(상태 아이콘, #96), 아래쪽 설정.
  // 설정 탭을 보면 이 패널 자체가 설정 메뉴로 바뀐다(#103 작업 중 요청).
  import logo from "../assets/calcifer.svg";
  import { t } from "../i18n/index.svelte";
  import { api, errText, shownStatus, type Hit, type Row, type Status } from "../app";
  import StatusIcon from "./StatusIcon.svelte";
  import Icon from "./Icon.svelte";
  import UsageBar from "./UsageBar.svelte";
  import ServiceIcon, { serviceOf } from "./ServiceIcon.svelte";
  import { rowLine } from "./rowline";
  import { copyText } from "./clipboard";
  import { SETTINGS, SETTINGS_PAGES, homeOf, ui } from "./store.svelte";

  let query = $state("");
  // 내용 검색(#120 P1-7): 입력이 멈추면(0.2초) 엔진에 묻는다. 제목·폴더 이름은 화면에서 바로 거른다
  // 답이 어느 검색어 것인지 함께 둔다: 검색어를 바꾼 직후 앞 검색어 결과로 거르지 않게
  let found = $state<{ q: string; by: Record<string, Hit> }>({ q: "", by: {} });
  const hits = $derived(found.q === query.trim() ? found.by : {});
  $effect(() => {
    const q = query.trim();
    if (!q) return;
    let gone = false;
    const timer = setTimeout(() => {
      api
        .search(q)
        .then((list) => !gone && (found = { q, by: Object.fromEntries(list.map((h) => [h.id, h])) }))
        .catch(() => {});
    }, 200);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  });
  /** 미리보기에서 검색어 자리를 나눈다(굵게 보이려고). 대소문자는 가리지 않는다 */
  function parts(text: string, q: string): { t: string; on: boolean }[] {
    const low = text.toLowerCase();
    const k = q.trim().toLowerCase();
    if (!k) return [{ t: text, on: false }];
    const out: { t: string; on: boolean }[] = [];
    let i = 0;
    for (let at = low.indexOf(k); at >= 0; at = low.indexOf(k, i)) {
      if (at > i) out.push({ t: text.slice(i, at), on: false });
      out.push({ t: text.slice(at, at + k.length), on: true });
      i = at + k.length;
    }
    if (i < text.length) out.push({ t: text.slice(i), on: false });
    return out;
  }
  function openHit(r: Row) {
    const h = hits[r.id];
    if (h) ui.focus = { id: r.id, index: h.index };
    ui.open(r.id);
  }
  let folded = $state<Record<string, boolean>>({});
  let menu = $state<string | null>(null);
  let editing = $state<string | null>(null);
  let editText = $state("");
  // 둘째 줄의 지난 시간(#118). 도는 대화가 있으면 1초, 없으면 30초마다 다시 센다
  let now = $state(Math.floor(Date.now() / 1000));
  const ticking = $derived(ui.rows.some((r) => r.live));
  $effect(() => {
    const timer = setInterval(() => (now = Math.floor(Date.now() / 1000)), ticking ? 1000 : 30000);
    return () => clearInterval(timer);
  });

  // 묶음 머리에는 안에서 가장 급한 상태(확인 > 진행 > 실패 > 새 답)를 보인다
  const ORDER: (Status | "pick")[] = ["waiting", "pick", "running", "queued", "failed", "unread"];
  function worst(rows: Row[]): Status | "pick" | "none" {
    return ORDER.find((s) => rows.some((r) => shownStatus(r) === s)) ?? "none";
  }

  // 폴더 → 대화 → 딸린 대화(이슈 327). 딸린 대화(여러 안·나눠 맡긴 일)는 사본 폴더를 쓰지만 원래 폴더 아래,
  // 갈라져 나온 대화 밑에 보인다. 그 대화가 없으면(지웠거나 예전에 만든 것) 폴더 바로 아래에 둔다
  type Node = { row: Row; kids: Row[] };
  const groups = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const shown = ui.rows.filter((r) => !q || r.title.toLowerCase().includes(q) || (r.origin_name ?? r.folder_name).toLowerCase().includes(q) || !!hits[r.id]);
    const byId = new Map(shown.map((r) => [r.id, r]));
    // 딸린 줄이 되는 조건: 부모가 보이고, 그 부모는 딸린 대화가 아니다. 그 밖(깊은 단계·자기 자신·순환)은 폴더 바로 아래에 둬 줄이 사라지지 않게 한다
    const under = (r: Row) => {
      const p = r.parent && r.parent !== r.id ? byId.get(r.parent) : undefined;
      return p && !(p.parent && p.parent !== p.id && byId.has(p.parent)) ? p : undefined;
    };
    const map = new Map<string, { name: string; repo: boolean; rows: Row[]; nodes: Node[] }>();
    const nodes = new Map<string, Node>();
    for (const r of shown) {
      // 딸린 줄은 부모의 폴더에 든다
      const top = under(r) ?? r;
      const folder = homeOf(top)!;
      if (!map.has(folder)) map.set(folder, { name: top.origin_name ?? top.folder_name, repo: !!top.repo, rows: [], nodes: [] });
      if (top !== r) continue;
      const node = { row: r, kids: [] };
      nodes.set(r.id, node);
      map.get(folder)!.nodes.push(node);
    }
    for (const r of shown) {
      const p = under(r);
      if (p) nodes.get(p.id)!.kids.push(r);
    }
    // 폴더 순서는 그 폴더의 가장 오래된 대화로 정한다(이슈 303): 새 대화를 만들어도 폴더가 위로 튀지 않고, 처음 쓰는 폴더만 맨 위에 생긴다.
    // 검색으로 줄이 걸러져도 순서가 같게 전체 목록으로 센다. 가장 오래된 대화를 지우면 그 폴더 자리는 바뀔 수 있다
    const oldest = new Map<string, number>();
    ui.rows.forEach((r, i) => oldest.set(homeOf(r)!, i));
    return [...map.entries()]
      .sort((a, b) => (oldest.get(a[0]) ?? 0) - (oldest.get(b[0]) ?? 0))
      .map(([folder, g]) => ({ folder, ...g, rows: g.nodes.flatMap((n) => [n.row, ...n.kids]) }));
  });
  /** 딸린 줄에 보일 이름: 엔진이 붙인 제목("부모 제목 (안 1)") 그대로면 짧은 이름표만, 사용자가 이름을 바꿨으면 그 제목 */
  const kidName = (r: Row) => (r.label && r.title.endsWith(` (${r.label})`) ? r.label : r.title);

  async function exportChat(id: string, format: "md" | "html" | "pdf") {
    menu = null;
    try {
      if (format === "pdf") ui.say(t("PDF 를 만드는 중이에요…"));
      const p = await api.exportChat(id, format);
      if (p) ui.say(t("내보냈어요: {path}", { path: p }));
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  function reveal(id: string) {
    menu = null;
    api.reveal(id).catch((e) => ui.say(errText(e), true));
  }

  function startRename(r: Row) {
    menu = null;
    editing = r.id;
    editText = r.title;
  }

  async function finishRename(r: Row) {
    if (editing !== r.id) return;
    editing = null;
    if (editText.trim() && editText.trim() !== r.title) {
      const { api, errText } = await import("../app");
      try {
        await api.rename(r.id, editText.trim());
        await ui.refresh();
      } catch (e) {
        ui.say(errText(e), true);
      }
    }
  }

  function keyRename(e: KeyboardEvent, r: Row) {
    if (e.key === "Enter" && !e.isComposing) finishRename(r);
    if (e.key === "Escape") editing = null;
  }

  function focus(node: HTMLInputElement) {
    node.focus();
    node.select();
  }
</script>

<svelte:window onclick={() => (menu = null)} />

{#snippet rowItem(r: Row, parent: Row | null)}
{@const kid = !!parent}
          <div class="row" class:kid class:sel={ui.active === r.id} class:bold={r.status === "unread"}>
            {#if editing === r.id}
              <input class="edit" bind:value={editText} use:focus onblur={() => finishRename(r)} onkeydown={(e) => keyRename(e, r)} aria-label={t("대화 이름")} />
            {:else}
              {@const line = rowLine(r, now, ui.resume[r.id])}
              {@const hit = query.trim() ? hits[r.id] : undefined}
              <button class="open" type="button" onclick={() => openHit(r)} ondblclick={() => startRename(r)} title={parent ? t("'{parent}' 대화에서 따로 맡긴 대화예요: {title}", { parent: parent.title, title: r.title }) : r.title}
                aria-label={r.title} aria-describedby={hit ? `hit-${r.id}` : line ? `sub-${r.id}` : undefined}>
                <StatusIcon status={shownStatus(r)} />
                <span class="lines">
                  <span class="t">{kid ? kidName(r) : r.title}</span>
                  {#if hit}
                    <span class="hit" id="hit-{r.id}">{#each parts(hit.snippet, query) as p}{#if p.on}<b>{p.t}</b>{:else}{p.t}{/if}{/each}{#if hit.count > 1}<span class="more-hits"> {t("(외 {n}곳)", { n: hit.count - 1 })}</span>{/if}</span>
                  {:else if line}
                    <span class="sub" id="sub-{r.id}" class:live={!!r.live}>
                      <span class="state">{line.state}</span>
                      {#if line.model}
                        <span class="model" title={line.model}><ServiceIcon kind={serviceOf(r.meta, "Claude Code")} size={12} /><span class="mname">{line.model}</span></span>
                      {/if}
                      {#if line.time}<span class="time">{line.time}</span>{/if}
                    </span>
                  {/if}
                </span>
              </button>
              {#if r.status === "unread"}<span class="dot" aria-hidden="true"></span>{/if}
              <button class="more" type="button" aria-label={t("{name} 메뉴", { name: r.title })} onclick={(e) => { e.stopPropagation(); menu = menu === r.id ? null : r.id; }}>⋯</button>
              {#if menu === r.id}
                <div class="menu" role="menu">
                  <button type="button" role="menuitem" onclick={() => startRename(r)}>{t("이름 바꾸기")}</button>
                  <button type="button" role="menuitem" onclick={() => { menu = null; ui.share(r.id); }}>{t("결과 공유")}</button>
                  <button type="button" role="menuitem" title={t("같은 와이파이의 휴대폰·컴퓨터에서 이 폴더를 링크로 열어요")}
                    onclick={() => { menu = null; ui.lanning = r.id; }}>{t("같은 와이파이로 보여 주기")}</button>
                  <button type="button" role="menuitem" title={t("이 폴더의 일을 Claude Code 클라우드로 넘겨 맥을 덮어도 계속해요")}
                    onclick={() => { menu = null; ui.clouding = r.id; }}>{t("클라우드로 넘기기")}</button>
                  <button type="button" role="menuitem" title={t("메모·문서에 붙여 두면 눌러서 이 대화를 바로 열 수 있어요")}
                    onclick={() => { menu = null; void copyText(`calcifer://chat/${r.id}`, t("대화 링크를 복사했어요. 메모에 붙여 두면 눌러서 바로 열 수 있어요.")); }}>{t("링크 복사")}</button>
                  <button type="button" role="menuitem" onclick={() => exportChat(r.id, "pdf")}>{t("PDF 로 내보내기")}</button>
                  <button type="button" role="menuitem" onclick={() => exportChat(r.id, "html")}>{t("웹페이지로 내보내기")}</button>
                  <button type="button" role="menuitem" onclick={() => exportChat(r.id, "md")}>{t("마크다운으로 내보내기")}</button>
                  <button type="button" role="menuitem" onclick={() => { menu = null; ui.guiding = r.id; }}>{t("폴더 지침")}</button>
                  <button type="button" role="menuitem" onclick={() => { menu = null; ui.packing = { id: r.id }; }}>{t("팀 꾸러미")}</button>
                  <button type="button" role="menuitem" onclick={() => { menu = null; ui.teaming = r.id; }}>{t("함께 쓰기")}</button>
                  <button type="button" role="menuitem" onclick={() => { menu = null; ui.scheduling = { id: r.id }; }}>{t("정해진 시간마다 돌리기")}</button>
                  <button type="button" role="menuitem" onclick={() => reveal(r.id)}>{t("폴더 열기")}</button>
                  <button type="button" role="menuitem" class="danger" onclick={async () => { menu = null; if (await ui.ask(t("'{name}' 대화를 지울까요? 이 대화의 기록과 변경 되돌리기 사본도 함께 지워지고, 되돌릴 수 없어요.", { name: r.title }), t("지우기"), t("그만두기"))) ui.remove(r.id); }}>{t("대화 지우기")}</button>
                </div>
              {/if}
            {/if}
          </div>
{/snippet}

<aside class="side">
{#if ui.active === SETTINGS}
  <button class="back" type="button" onclick={() => ui.leaveSettings()}>
    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10 3.5 5.5 8l4.5 4.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>
    {t("대화로 돌아가기")}
  </button>
  <div class="stitle">{t("설정")}</div>
  <nav class="snav" aria-label={t("설정 메뉴")}>
    {#each SETTINGS_PAGES as [key, label]}
      <button type="button" class:on={ui.settingsPage === key} aria-current={ui.settingsPage === key ? "page" : undefined}
        onclick={() => (ui.settingsPage = key)}><Icon name={key} />{t(label)}</button>
    {/each}
  </nav>
  <div class="side-bottom">
    <div class="ver"><span data-testid="version">{ui.version ? `Calcifer ${ui.version}` : "Calcifer"}</span></div>
  </div>
{:else}
  <div class="brand"><img class="logo" src={logo} alt="" />Calcifer</div>
  <button class="btn new" type="button" onclick={() => ui.newChat()}>＋ {t("새 대화")}</button>
  <input class="search" type="search" placeholder={t("대화 검색")} bind:value={query} aria-label={t("대화 검색")} />
  <div class="section">{t("폴더별 대화")}</div>
  <nav class="chats" aria-label={t("대화 목록")}>
    {#if !groups.length}
      <p class="empty">{query ? t("찾는 대화가 없어요.") : t("아직 대화가 없어요.")}</p>
    {/if}
    {#each groups as g (g.folder)}
      <div class="group" title={g.folder}>
        <button class="fold" type="button" onclick={() => (folded[g.folder] = !folded[g.folder])} aria-expanded={!folded[g.folder]}>
          <span class="caret" aria-hidden="true"><Caret open={!folded[g.folder]} /></span>
          {#if g.repo}
            <span class="kind" role="img" title={t("저장 기록이 있는 폴더예요. 바꾼 내용을 기록으로 남길 수 있어요")} aria-label={t("저장 기록이 있는 폴더예요. 바꾼 내용을 기록으로 남길 수 있어요")}><Icon name="repo" size={14} /></span>
          {:else}
            <span class="kind" aria-hidden="true"><Icon name="folder" size={14} /></span>
          {/if}
          <span class="gname">{g.name}</span>
          <StatusIcon status={worst(g.rows)} />
          <span class="count" title={g.rows.length > g.nodes.length ? t("대화 {n}개, 딸린 대화 {k}개", { n: g.nodes.length, k: g.rows.length - g.nodes.length }) : t("대화 {n}개", { n: g.nodes.length })}>{g.nodes.length}</span>
        </button>
        <button class="plus" type="button" title={t("이 폴더에서 새 대화")} aria-label={t("{name} 폴더에서 새 대화", { name: g.name })} onclick={() => ui.startIn(g.folder)}>＋</button>
      </div>
      {#if !folded[g.folder]}
        <div class="tree">
          {#each g.nodes as n (n.row.id)}
            {@render rowItem(n.row, null)}
            {#if n.kids.length}
              <div class="kids" role="group" aria-label={t("'{name}'에 딸린 대화", { name: n.row.title })}>
                {#each n.kids as k (k.id)}{@render rowItem(k, n.row)}{/each}
              </div>
            {/if}
          {/each}
        </div>
      {/if}
    {/each}
  </nav>
  <div class="side-bottom">
    <UsageBar />
    <div class="ver">
      <span data-testid="version">{ui.version ? `Calcifer ${ui.version}` : "Calcifer"}</span>
      <button class="btn ghost gear" type="button" onclick={() => ui.openSettings()}>
        <Icon name="gear" size={14} />
        {t("설정")}
      </button>
    </div>
    {#if ui.update}
      <button class="update" type="button" disabled={ui.installing !== null} onclick={() => ui.openUpdate()}>{ui.installing === null
        ? ui.canInstall ? t("새 버전 {v} 업데이트", { v: ui.update.version }) : t("새 버전 {v} 받기", { v: ui.update.version })
        : ui.installing < 0 ? t("새 버전 받는 중") : t("새 버전 받는 중 {p}%", { p: ui.installing })}</button>
    {/if}
  </div>
{/if}
</aside>

<style>
  .side {
    width: 236px; flex: none; display: flex; flex-direction: column; min-height: 0;
    padding: 16px 12px 12px; background: var(--sidebar); border-right: 1px solid var(--border);
  }
  .brand { display: flex; align-items: center; gap: 8px; padding: 0 6px 12px; font-weight: 700; font-size: var(--fs-window); }
  .logo { width: 24px; height: 24px; }
  .btn {
    padding: 9px 12px; border: 1px solid var(--border); border-radius: var(--r-md);
    background: var(--surface); font-weight: 500; font-size: var(--fs-small); cursor: pointer; text-align: center;
  }
  .btn:hover { background: var(--surface-hover); }
  .btn.ghost { background: transparent; border-color: transparent; color: var(--text-2); text-align: left; }
  .btn.ghost:hover { background: var(--surface-hover); }
  .search {
    margin: 8px 0 14px; border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 10px;
    background: var(--surface); color: var(--text-1); font: inherit;
  }
  .section { font-size: var(--fs-small); color: var(--text-3); padding: 0 6px 6px; }
  .chats { flex: 1; overflow-y: auto; min-height: 0; margin: 0 -4px; padding: 0 4px 12px; }
  .empty { color: var(--text-3); font-size: var(--fs-small); padding: 4px 6px; margin: 0; text-wrap: pretty; word-break: keep-all; }
  .group { display: flex; align-items: center; }
  .fold {
    flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 6px; border: 0; background: none;
    font-weight: 600; cursor: pointer; border-radius: var(--r-md); text-align: left;
  }
  .fold:hover { background: var(--surface-hover); }
  .caret { color: var(--text-3); width: 10px; display: inline-grid; place-items: center; flex: none; }
  .gname { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count { color: var(--text-3); font-weight: 400; font-size: var(--fs-small); }
  .plus { width: 24px; height: 24px; border: 0; background: none; color: var(--text-3); cursor: pointer; border-radius: var(--r-sm); }
  .plus:hover { background: var(--surface-hover); color: var(--text-1); }
  .row { position: relative; display: flex; align-items: center; border-radius: var(--r-md); color: var(--text-2); }
  .row:hover { background: var(--surface-hover); }
  .row.sel { background: var(--surface-selected); color: var(--text-1); }
  .row.bold .t { color: var(--text-1); font-weight: 700; }
  /* 나무 구조(이슈 327): 폴더 아래 대화, 대화 아래 딸린 대화를 세로 선과 들여쓰기로 잇는다 */
  .tree { margin: 0 0 6px 11px; padding-left: 7px; border-left: 1px solid var(--border-strong); }
  .kids { margin-left: 16px; padding-left: 6px; border-left: 1px solid var(--border-strong); }
  .row.kid { font-size: var(--fs-small); }
  .row.kid .open { padding-top: 4px; padding-bottom: 4px; }
  .row.kid .more { top: 2px; }
  .row.kid .sub { display: none; } /* 딸린 대화는 한 줄로(시안). 상태는 앞 아이콘이 전한다 */
  .tree .open { padding-left: 6px; } /* 들여쓴 만큼 글자 칸을 되찾는다 */
  /* 초록 점은 ⋯ 단추 자리에 겹친다: 글자 칸을 쓰지 않고, 마우스를 올려도 제목이 밀리지 않는다 */
  .dot { position: absolute; right: 10px; top: 13px; width: 7px; height: 7px; border-radius: 50%; background: var(--success); pointer-events: none; }
  .row.kid .dot { top: 10px; }
  .row:hover .dot, .row.sel .dot, .row:focus-within .dot { opacity: 0; }
  .kind { display: inline-grid; place-items: center; flex: none; color: var(--text-2); }
  .open {
    flex: 1; min-width: 0; display: flex; align-items: flex-start; gap: 8px; padding: 7px 4px 7px 10px;
    border: 0; background: none; color: inherit; cursor: pointer; text-align: left;
  }
  /* 앞 아이콘은 제목 줄과 가운데를 맞춘다: 위로 붙이면 14px 아이콘이 글자 줄(약 17px)보다 낮아 위로 떠 보인다.
     아이콘 칸 높이를 제목 한 줄 높이로 둔다(1lh 를 모르는 웹뷰는 앞 값을 쓴다) */
  .open > :global(.ico) { height: 17px; height: 1lh; }
  .lines { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .t { min-width: 0; margin-right: 22px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .hit { font-size: var(--fs-tiny); color: var(--text-2); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; word-break: keep-all; overflow-wrap: anywhere; }
  .hit b { color: var(--text-1); font-weight: 600; }
  .more-hits { color: var(--text-3); margin-left: 4px; }
  .sub { display: flex; align-items: center; gap: 8px; min-width: 0; font-size: var(--fs-tiny); color: var(--text-3); }
  .sub.live .state { color: var(--primary); }
  /* 폭이 모자라면 상태(몇 단계인지)는 끝까지 보이고, 모델 이름은 다 들어갈 때만 보인다.
     안 들어가면 이름이 둘째 줄로 넘어가 가려져 아이콘만 남는다(반쯤 잘린 이름을 보이지 않게). 이름은 title 로 */
  .state { flex: 0 1 auto; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .model { flex: 1 1 0; min-width: 12px; display: flex; flex-wrap: wrap; align-content: flex-start; align-items: center; gap: 2em 4px; height: 1.5em; overflow: hidden; }
  /* 이름이 다음 줄로 넘어가 가려지면 아이콘만 남아 위로 붙는다: 아이콘 위아래를 줄 높이만큼 채워 가운데에 둔다 */
  .model > :global(.ic) { margin-block: calc((1.5em - 12px) / 2); }
  .mname { white-space: nowrap; line-height: 1.5em; }
  .time { flex: none; margin-left: auto; font-variant-numeric: tabular-nums; }
  /* ⋯ 단추는 제목 줄 오른쪽에 띄운다: 둘째 줄(상태·시간)이 줄 끝까지 써서 들여쓴 목록에서도 몇 단계인지가 잘리지 않는다 */
  .more { position: absolute; right: 2px; top: 4px; width: 24px; height: 22px; border: 0; background: none; color: var(--text-3); cursor: pointer; opacity: 0; border-radius: var(--r-sm); }
  .row:hover .more, .row.sel .more, .more:focus-visible { opacity: 1; }
  .menu {
    position: absolute; right: 0; top: 100%; z-index: 10; display: flex; flex-direction: column; min-width: 140px;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 4px;
    border-color: var(--border-strong);
  }
  .menu button { border: 0; background: none; text-align: left; padding: 7px 10px; border-radius: var(--r-sm); cursor: pointer; }
  .menu button:hover { background: var(--surface-hover); }
  .menu .danger { color: var(--danger); }
  .edit { flex: 1; margin: 3px 4px; padding: 4px 6px; font: inherit; border: 1px solid var(--focus); border-radius: var(--r-sm); background: var(--surface); color: var(--text-1); }
  .back {
    display: flex; align-items: center; gap: 6px; padding: 7px 8px; margin-bottom: 10px; border: 0; background: none;
    color: var(--text-2); font-size: var(--fs-small); cursor: pointer; border-radius: var(--r-md); text-align: left;
  }
  .back:hover { background: var(--surface-hover); color: var(--text-1); }
  .back svg { width: 14px; height: 14px; flex: none; }
  .stitle { font-weight: 700; font-size: var(--fs-window); padding: 0 8px 10px; }
  .snav { flex: 1; display: flex; flex-direction: column; gap: 2px; overflow-y: auto; min-height: 0; }
  .snav button {
    display: flex; align-items: center; gap: 10px; text-align: left; border: 0; background: none; padding: 8px 10px; border-radius: var(--r-md);
    color: var(--text-2); cursor: pointer; font-size: var(--fs-body);
  }
  .snav button:hover { background: var(--surface-hover); }
  .snav button.on { background: var(--surface-selected); color: var(--text-1); font-weight: 600; }
  .snav button :global(.i) { color: var(--text-3); }
  .snav button.on :global(.i) { color: var(--text-1); }
  .side-bottom { display: flex; flex-direction: column; gap: 2px; border-top: 1px solid var(--border); padding-top: 8px; }
  .ver { display: flex; align-items: center; justify-content: space-between; padding: 6px 6px 0; color: var(--text-3); font-size: var(--fs-small); }
  .gear { display: flex; align-items: center; gap: 6px; padding: 6px 8px; }
  .update {
    margin-top: 6px; padding: 7px 10px; border: 1px solid var(--accent); border-radius: var(--r-md);
    background: var(--accent-soft); color: var(--accent-text); font-weight: 600; font-size: var(--fs-small); cursor: pointer;
  }
</style>
