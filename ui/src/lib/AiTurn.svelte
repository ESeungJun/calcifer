<script lang="ts">
  import Caret from "./Caret.svelte";
  // AI 쪽 한 차례: 접힌 작업 내역 + 답 말풍선·변경 계획 카드·변경 요약 카드·안내. 지금 도는 차례면 진행 줄.
  import { api, errText, type ChatAi, type Live, type Resume, type ServiceKind, type Target, type View } from "../app";
  import Markdown from "../Markdown.svelte";
  import ServiceIcon from "./ServiceIcon.svelte";
  import StatusIcon from "./StatusIcon.svelte";
  import Thumb from "./Thumb.svelte";
  import { ui } from "./store.svelte";
  import { clockAt, upcoming } from "./time";
  import LimitActions from "./LimitActions.svelte";
  import { limitOf } from "./carry";
  import { seconds, stageName, summary, tokens, type AiTurn } from "./turns";
  import DecideBox from "./DecideBox.svelte";
  import SplitCard from "./SplitCard.svelte";
  import { parseRoute, parseSplit, type Part } from "./split";
  import { fileKind, KIND_ICON } from "./filekind";
  import Icon from "./Icon.svelte";
  import { plainLine } from "./doing";
  import Progress from "./Progress.svelte";
  import { t } from "../i18n/index.svelte";

  let {
    id, turn, live = null, last = false, canRevert = false, locked = false, ai = null, revertAt = undefined, earlier = [], onlogin, onrevert, onrevertto, onchanges, onresend, resume = null, oncarry, onlater, onsize, onpick, onsplit, onroute, space = false, service = "claude",
  }: {
    id: string; turn: AiTurn; live?: Live | null; last?: boolean; canRevert?: boolean;
    /** 바뀐 내용은 볼 수 있지만 지금은 되돌릴 수 없는지(계획 확인·넘기는 중) */
    locked?: boolean;
    /** 이 대화에서만 쓰는 AI */
    ai?: ChatAi | null;
    service?: ServiceKind;
    onrevert: () => void;
    /** 바뀐 내용 보기(이슈 206). 없으면 단추를 숨긴다 */
    onchanges?: (path?: string) => void;
    /** '변경 되돌리기'를 붙일 요약 메시지 자리(#211 리뷰). 없으면 이 차례의 마지막 요약 카드 */
    revertAt?: number | null;
    /** 앞선 변경 시점으로 되돌릴 수 있는 요약 메시지 자리(이슈 210) */
    earlier?: number[];
    /** 그 요약의 변경 전으로 되돌리기(이슈 210) */
    onrevertto?: (msg: number) => void;
    /** 로그인이 풀려 실패했을 때: 입력창 위에 로그인 칸을 띄운다(이슈 483) */
    onlogin?: () => void;
    /** 이 차례의 요청을 그대로 다시 보내기(실패·중지·한도 뒤, #120 P1-8) */
    onresend?: () => void;
    /** 이 대화에서 이어 할 수 있는 한도 카드(이슈 481, 엔진이 정함) */
    resume?: Resume | null;
    /** 한도로 멈춘 일을 지금 잇기(to 가 없으면 멈춘 AI 로)·풀리는 시각에 잇기 예약(store 가 보낸다) */
    oncarry?: (card: View, to?: Target) => Promise<void>;
    onlater?: (card: View, at: number) => void;
    /** 카드 높이가 바뀔 때 맨 아래에 붙어 있게 한다 */
    onsize?: (change: () => void) => void;
    /** 보기 단추를 누르면 그 말을 보낸다(일하는 중이면 없음, #120 P1-3) */
    onpick?: (text: string) => unknown;
    /** 나눈 계획의 일을 따로 된 작업 공간에 맡긴다(이슈 145). 일하는 중이거나 작업 공간 안이면 없다 */
    onsplit?: (index: number, parts: Part[]) => Promise<boolean>;
    /** 폴더마다 맡기기(이슈 178). 일하는 중이면 없다 */
    onroute?: (index: number, parts: Part[]) => Promise<boolean>;
    /** 따로 된 작업 공간의 대화(이어받은 계획 카드는 보이지 않게, 이슈 145) */
    space?: boolean;
  } = $props();

  /** 이 차례의 한도 카드에 이어 하기 버튼이 있는지. 있으면 검은 버튼은 그 카드에 양보한다(이슈 481) */
  const carrying = $derived(!!resume && turn.shown.some((x) => x.kind === "limit" && x.index === resume.card));
  /** 다른 AI 가 이어받은 차례(같은 AI 로 이은 것은 알리지 않는다) */
  const handed = $derived(turn.handed && turn.handed.from !== turn.handed.to ? turn.handed : null);
  /** 한도 카드가 있으면 오류 카드는 따로 띄우지 않고, 원문은 한도 카드의 '자세히'에 접는다 */
  const hasLimit = $derived(turn.shown.some((x) => x.kind === "limit"));
  const limitError = $derived(hasLimit ? turn.shown.find((x) => x.kind === "error") : undefined);

  let open = $state(false);
  let openStage = $state<number | null>(null);
  let now = $state(Date.now() / 1000);

  $effect(() => {
    if (!live) return;
    const iv = setInterval(() => (now = Date.now() / 1000), 1000);
    return () => clearInterval(iv);
  });

  // 한도 카드의 남은 시간은 분 단위라 30초마다만 다시 센다
  $effect(() => {
    if (!turn.shown.some((v) => v.kind === "limit")) return;
    const iv = setInterval(() => (now = Date.now() / 1000), 30_000);
    return () => clearInterval(iv);
  });

  /** 보기 단추를 붙일 답: 이 차례의 마지막 답이고 그 뒤에는 '기억했어요' 같은 안내만 있을 때(이슈 120 P1-3) */
  const lastAnswer = $derived.by(() => {
    const i = turn.shown.findLastIndex((v) => v.kind === "answer");
    return i >= 0 && turn.shown.slice(i + 1).every((v) => v.kind === "memory" || v.kind === "note") ? i : -1;
  });
  const lastPlan = $derived(turn.shown.findLastIndex((v) => v.kind === "plan"));
  const lastSummary = $derived(turn.shown.findLastIndex((v) => v.kind === "summary"));
  /** 이 차례에서 실패한 단계가 있는지: 완료라고 말하지 않는다(이슈 483) */
  const broken = $derived(turn.stages.some((x) => x.log?.failed && !x.stopped) || turn.shown.some((x) => x.kind === "error" && x.fault?.cause !== "stop"));
  /** 사용자가 직접 멈춤: 실패로 보이지 않게 색 없이 알린다(이슈 469) */
  const halted = $derived(!broken && turn.shown.some((x) => x.fault?.cause === "stop"));
  /** 멈춤 때문에 안전 점검을 끝까지 못 함. 바뀐 파일 목록을 못 만든 때도 알린다 */
  const unchecked = $derived(turn.stages.some((x) => x.report?.title === "보안 검토" && x.report.fault?.cause === "stop")); // i18n-ok: 엔진 단계 이름과 비교
  /** 안전 점검이 찾은 수정할 것 수: 남았으면 '다 됐어요'라고만 말하지 않는다 */
  const toFix = $derived(turn.shown.reduce((n, x) => n + (x.kind === "review" ? (x.fixes?.length ?? 0) + (x.fixes_left ?? 0) : 0), 0));
  /** 파일이 그대로라고 말해도 되는지: 바꾼 것이 없고, 파일을 쓸 수도 있는 연결한 도구를 쓰지 않았다 */
  const untouched = $derived(lastSummary < 0 && !turn.stages.some((x) => x.log?.items.some((a) => a.kind === "연결"))); // i18n-ok: 엔진이 보내는 작업 종류와 비교
  const took = $derived(turn.stages.reduce((n, x) => n + (x.log?.seconds ?? 0), 0));
  /** 지금 되돌릴 수 있는 마지막 변경의 카드인지 */
  const mine = (v: View, i: number) => canRevert && (revertAt === undefined ? i === lastSummary : v.index === revertAt);
  /** 이 차례의 변경을 되돌리는 버튼이 카드에 있는지 */
  const revertable = $derived(!locked && turn.shown.some((x, k) => x.kind === "summary" && mine(x, k)));
  const waiting = $derived(!!live && live.status === "waiting");

  /** 보기 상자를 고르지 않고 닫았는지(이슈 323) */
  let choicesClosed = $state(false);
  /** 검토 결과 카드에서 펼친 보고서(이슈 149) */
  let openReview = $state<number | null>(null);
  /** 검토가 꼽은 고칠 것을 그대로 고쳐 달라는 요청 글 */
  function fixRequest(fixes: string[]): string {
    return t("검토에서 나온 것을 수정해 줘.\n{list}", { list: fixes.map((f) => `- ${f}`).join("\n") });
  }
  /** 설정에서 풀 수 있는 원인: 로그인, 오래된 AI 프로그램 */
  const SETTING: Record<string, boolean> = { login: true, old: true };
  function tag(kind: string) {
    return kind === "new" ? t("새 파일") : kind === "mod" ? t("바뀐 파일") : t("지운 파일");
  }

  // 만든 웹페이지는 Calcifer 미리보기 창에 띄운다(이슈 141). 창 안 도구줄에 '브라우저로 열기'가 있다
  async function openPage(path: string) {
    try {
      const note = await api.pagePreview(id, path);
      if (note) ui.say(note);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  function openRecalled(rid: string) {
    if (ui.rows.some((r) => r.id === rid)) ui.open(rid);
    else ui.say(t("그 대화를 찾지 못했어요. 지웠을 수 있어요."), true);
  }

  /** 작업 내역의 단계 한 줄: 끝·실패, 걸린 시간, 토큰 */
  function stageMeta(log: { failed: boolean; seconds: number; tokens?: number | null }, stopped = false): string {
    const time = seconds(log.seconds);
    if (stopped) return t("멈춤 ({time})", { time });
    if (log.tokens) {
      const tok = tokens(log.tokens);
      return log.failed ? t("실패 ({time}, 토큰 {tokens})", { time, tokens: tok }) : t("끝 ({time}, 토큰 {tokens})", { time, tokens: tok });
    }
    return log.failed ? t("실패 ({time})", { time }) : t("끝 ({time})", { time });
  }
</script>

{#if turn.stages.length || turn.shown.length || live || handed}
  <div class="ai">
    <span class="avatar"><ServiceIcon kind={service} /></span>
    <div class="col">
      {#if handed}
        <!-- 누가 이어받았는지는 새 차례에 둔다(이슈 481): 다시 보내기로 넘기면 한도 카드가 이전 판으로 들어가 사라진다 -->
        <div class="handed">
          <span>{handed.auto
            ? t("{from} 사용량을 다 써서 {ai} 가 자동으로 이어받았어요. ({time})", { from: handed.from, ai: handed.to, time: clockAt(handed.at, now) })
            : t("{ai} 가 이어받았어요.", { ai: handed.to })}{#if handed.auto && waiting}{" "}{handed.kind === "resend" ? t("계획을 확인해 주세요.") : t("남은 계획을 확인해 주세요.")}{/if}</span>
          {#if last && !hasLimit && ai?.service === handed.to}
            <span>{ai.until && ai.until > now ? t("{when}까지 이 대화만 {ai} 로 보내요.", { when: upcoming(ai.until, now), ai: ai.service }) : t("이 일이 끝날 때까지 이 대화만 {ai} 로 보내요.", { ai: ai.service })}</span>
          {/if}
          {#if last}<button class="link sub" type="button" onclick={() => ui.openSettings("general", "limit-next")}>{t("자동으로 넘기기 설정")}</button>{/if}
        </div>
      {/if}
      {#if turn.stages.length}
        <div class="log">
          <button class="head" type="button" onclick={() => (open = !open)} aria-expanded={open}>
            <span class="caret"><Caret {open} /></span><b>{t("작업 내역")}</b><span class="sum">{summary(turn.stages)}</span>
          </button>
          {#if open}
            <div class="items">
              {#each turn.stages as st, i}
                {#if st.log}
                  {#each st.log.items as it}
                    <!-- i18n-ok: 엔진이 보내는 작업 종류와 비교 -->
                    {#if it.kind === "생각"}
                      <!-- AI 가 생각한 글은 길어서 첫 줄만 보이고 눌러 펼친다(이슈 132) -->
                      <details class="it think">
                        <summary><span class="k">{t("생각")}</span><span class="first">{plainLine(it.detail)}</span></summary>
                        <p>{it.detail}</p>
                      </details>
                    {:else}
                      <div class="it"><span class="k">{it.kind}</span><code>{it.detail}</code></div>
                    {/if}
                  {/each}
                  {#if st.log.denied.length}
                    <div class="it"><span class="k">{t("막힘")}</span><span>{t("{tools} 사용을 막았어요. 파일은 바뀌지 않았어요.", { tools: st.log.denied.join(", ") })}</span></div>
                  {/if}
                {/if}
                <div class="stage">
                  <b>{stageName(st.log?.stage ?? st.report?.title ?? "")}</b>
                  {#if st.log}
                    <span class="meta">{stageMeta(st.log, st.stopped)}</span>
                  {/if}
                  {#if st.report}
                    <button class="link" type="button" onclick={() => (openStage = openStage === i ? null : i)}>
                      {openStage === i ? t("보고서 접기") : t("보고서 보기")}
                    </button>
                  {/if}
                </div>
                {#if st.report && openStage === i && st.report.html}
                  <div class="report"><Markdown html={st.report.html} /></div>
                {/if}
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      {#each turn.shown as v, i}
        {#if v.kind === "answer" && v.html}
          <div class="b">
            <!-- i18n-ok: turns.ts 가 붙인 표시 값과 비교 -->
            {#if v.title === "결과 보고"}<div class="role">{t("결과 보고")}</div>{/if}
            <Markdown html={v.html} />
          </div>
          {@const parts = parseSplit(v.body)}
          {#if parts.length && !space}
            <SplitCard {id} index={v.index} {parts} {onsplit} />
          {/if}
          {@const routed = parseRoute(v.body)}
          {#if routed.length && !space}
            <SplitCard {id} index={v.index} parts={routed} onsplit={onroute} route />
          {/if}
          {#if v.choices?.length && last && i === lastAnswer}
            <!-- AI 가 고르라고 낸 보기: 누르면 그 말을 그대로 보낸다(이슈 120 P1-3). 마지막 답에만, 일하는 중이면 잠금 -->
            <!-- 번호·키보드로 고르는 확인 상자(이슈 260). 마지막은 '직접 쓰기' -->
            {@const opts = [...v.choices.map((c) => ({ label: c })), { label: t("직접 쓰기"), desc: t("보기에 없으면 여기에 적어 주세요"), write: true }]}
            <div class="choices">
              {#if choicesClosed}
                <!-- 고르지 않고 닫은 보기(이슈 323): 다시 열 수 있게 한 줄만 남긴다 -->
                <button type="button" class="link sub" onclick={() => (choicesClosed = false)}>{t("보기 다시 열기")}</button>
              {:else}
                <DecideBox label={t("보기")} title={t("하나를 골라 주세요")} options={opts} disabled={!onpick} active={!waiting && !!onpick}
                  onpick={(k) => onpick?.(v.choices![k])} onwrite={(text) => onpick?.(text)} onclose={() => (choicesClosed = true)} />
              {/if}
            </div>
          {/if}
        {:else if v.kind === "plan"}
          {@const asking = waiting && last && i === lastPlan}
          <!-- 계획은 AI 말로 보인다(이슈 431 시안 2.1). 정하는 자리는 입력창 위(PlanDecide)라 여기엔 결정·체크 상자가 없다 -->
          <div class="card plan" class:done={!asking}>
            <div class="role">{asking ? t("변경 계획, 아래에서 골라 주세요") : t("변경 계획")}</div>
            {#if v.html}<Markdown html={v.html} />{/if}
            {#if !asking && (v.outs?.length || v.deletes?.length || v.runs?.length)}
              <!-- 지나간 계획: 지울 파일·명령을 기록으로만 남긴다(이슈 140·150) -->
              <ul class="planned">
                {#if v.outs?.length}<li>{t("연결한 도구로 할 일 {n}개", { n: v.outs.length })}<ul>{#each v.outs as o, k (k)}<li>{o}</li>{/each}</ul></li>{/if}
                {#if v.deletes?.length}<li>{t("지울 파일 {n}개", { n: v.deletes.length })}: {v.deletes.slice(0, 5).join(", ")}{v.deletes.length > 5 ? " …" : ""}</li>{/if}
                {#if v.runs?.length}<li>{t("실행할 명령 {n}개", { n: v.runs.length })}: <code>{v.runs.map((r) => r.cmd).join(" · ")}</code></li>{/if}
              </ul>
            {/if}
          </div>
        {:else if v.kind === "review"}
          <!-- 검토 결과(이슈 149): 고칠 것을 목록으로, 마지막 차례면 한 번에 고쳐 달라고 보낼 수 있다 -->
          <div class="card review">
            <div class="role" class:has-fix={v.fixes?.length}>{v.fixes?.length ? t("검토 결과: 수정할 것 {n}건", { n: v.fixes.length + (v.fixes_left ?? 0) }) : t("검토 결과")}</div>
            {#if v.fixes?.length}
              <ul class="fixes">{#each v.fixes as f}<li>{f}</li>{/each}</ul>
              {#if v.fixes_left}<div class="hint">{t("그 밖에 {n}건은 보고서에 있어요.", { n: v.fixes_left })}</div>{/if}
              {#if last}
                <div class="acts">
                  <button class="btn" type="button" disabled={!onpick} title={onpick ? undefined : t("지금 일이 끝나면 누를 수 있어요")}
                    onclick={() => onpick?.(fixRequest(v.fixes ?? []))}>{t("모두 수정")}</button>
                </div>
                <div class="hint">
                  {ui.prefs.confirm === "trust"
                    ? t("목록을 새 요청으로 보내요(바로 수정해요). 수정하고 나면 지금 변경은 '변경 되돌리기'로 돌릴 수 없어요.")
                    : t("목록을 새 요청으로 보내요(계획을 먼저 보여 드려요). 수정하고 나면 지금 변경은 '변경 되돌리기'로 돌릴 수 없어요.")}
                </div>
              {/if}
            {:else}
              <div>{t("목록으로 정리된 수정할 것은 없어요. 자세한 내용은 '보고서 보기'에서 확인해 주세요.")}</div>
            {/if}
            {#if v.html}
              <button class="link" type="button" aria-expanded={openReview === i} onclick={() => (openReview = openReview === i ? null : i)}>{openReview === i ? t("보고서 접기") : t("보고서 보기")}</button>
              {#if openReview === i}<div class="report"><Markdown html={v.html} /></div>{/if}
            {/if}
          </div>
        {:else if v.kind === "summary"}
          {@const pages = v.files.filter((f) => f.page)}
          <div class="card summary">
            <div class="fin">
              {#if v.changes.length}
                {#if broken}<StatusIcon status="failed" />{:else if !halted}<span class="ok" aria-hidden="true"><Icon name="check" size={11} /></span>{/if}
                <b>{broken || halted ? t("여기까지 바꿨어요") : toFix ? t("다 만들었어요. 수정할 것 {n}건", { n: toFix }) : t("다 됐어요")}</b>
              {/if}
              <span class="what">{v.head}{#if took && i === lastSummary}{" "}({seconds(took)}){/if}</span>
            </div>
            {#if v.changes.length}
              <ul class="files" role="list">
                {#each v.changes as c}
                  <li>
                    <Icon name={KIND_ICON[fileKind(c.path)]} size={17} />
                    <span class="path" title={c.path}>{c.path}</span><span class="kind {c.gone ? "" : c.tag}">{c.gone ? t("지금은 없어요") : tag(c.tag)}</span>
                    {#if mine(v, i) && onchanges && !c.gone}<button class="link sub" type="button" aria-label={t("{path} 바뀐 내용 보기", { path: c.path })} onclick={() => onchanges(c.path)}>{t("바뀐 곳")}</button>{/if}
                  </li>
                {/each}
                {#if v.more}<li class="more">{v.more}</li>{/if}
              </ul>
            {/if}
            {#if v.files.some((f) => f.image)}
              <div class="thumbs">
                {#each v.files.filter((f) => f.image) as f}<Thumb {id} file={f} size={96} />{/each}
              </div>
            {/if}
            <div class="acts">
              <!-- 먼저 할 일 하나만 주 단추(미리보기, 없으면 바뀐 내용 보기). 나머지는 조용하게, 공유는 맨 뒤(이슈 442) -->
              {#each pages as f, k}
                <button class="btn" class:primary={k === 0 && i === lastSummary && !carrying && !locked} type="button" onclick={() => openPage(f.path)}>{t("{name} 미리보기", { name: f.name })}</button>
              {/each}
              {#if mine(v, i)}
                {#if onchanges}<button class="btn {pages.length ? "ghost" : carrying || locked ? "" : "primary"}" type="button" onclick={() => onchanges()}>{t("바뀐 내용 보기")}</button>{/if}
                {#if !locked}<button class="btn ghost" type="button" onclick={onrevert}>{t("변경 되돌리기")}</button>{/if}
              {:else if onrevertto && earlier.includes(v.index)}
                <button class="btn ghost" type="button" onclick={() => onrevertto(v.index)}>{t("이 변경 전으로 되돌리기")}</button>
              {/if}
              {#if i === lastSummary}
                <button class="btn ghost" type="button" onclick={() => ui.share(id)}>{t("결과 공유")}</button>
              {/if}
            </div>
          </div>
        {:else if v.kind === "error"}
          {#if !hasLimit}
            {@const stop = v.fault?.cause === "stop"}
            <div class="card" class:error={!stop} class:stopped={stop}>
              <!-- 원인을 제목으로, 원인에 맞는 할 일을 버튼으로(이슈 483). 모르는 원인이면 어느 단계에서 멈췄는지 -->
              <!-- i18n-ok: 엔진이 보내는 단계 이름과 비교 -->
              <div class="role">{#if !stop}<Icon name="warn" size={16} />{/if}{v.fault ? v.fault.title : v.title === "요청 확인 실패" ? t("요청을 처리하지 못했어요") : t("{stage} 단계가 끝나지 않았어요", { stage: stageName(v.title) })}</div>
              {#if v.fault}{#if v.fault.todo}<p>{v.fault.todo}</p>{/if}{:else if v.html}<Markdown html={v.html} />{:else}<p>{v.body}</p>{/if}
              {#if stop && unchecked}<p class="next">{t("안전 점검은 끝까지 하지 않았어요.")}</p>{/if}
              <!-- i18n-ok: 요청 확인은 읽기만 하는 단계 -->
              {#if v.title === "요청 확인 실패"}
                <!-- 이 단계에는 이번 요청의 변경이 없다. 앞 요청의 변경을 되돌리라고 권하지 않는다 -->
                {#if untouched}<p class="next">{t("파일은 바뀌지 않았어요.")}</p>{/if}
              {:else if revertable}<p class="next">{t("바뀐 파일은 '변경 되돌리기'로 되돌릴 수 있어요.")}</p>{/if}
              {#if last && !live && (onresend || SETTING[v.fault?.cause ?? ""])}
                {@const page = SETTING[v.fault?.cause ?? ""]}
                <div class="acts">
                  {#if page}<button class="btn primary" type="button" onclick={() => (v.fault?.cause === "login" && onlogin ? onlogin() : ui.openSettings("general"))}>{v.fault?.cause === "login" ? t("로그인하기") : t("설정 열기")}</button>{/if}
                  {#if onresend}<button class="btn" class:primary={!page && !stop && v.fault?.cause !== "credit" && v.fault?.cause !== "model"} type="button" onclick={onresend}>{t("다시 보내기")}</button>{/if}
                </div>
              {/if}
              {#if v.fault?.raw}<details class="raw"><summary>{t("자세히")}</summary><p>{v.fault.raw}</p></details>{/if}
            </div>
          {/if}
        {:else if v.kind === "limit"}
          <div class="card limit">
            <div class="role">{t("{service} 사용량 한도", { service: limitOf(v).service })}</div>
            <LimitActions {id} {v} resume={resume?.card === v.index ? resume : null} handing={last ? live?.handing : null} {now} {onsize}
              oncarry={oncarry && ((to) => oncarry(v, to))} onlater={(at) => onlater?.(v, at)} />
            {#if limitError}
              <details class="raw"><summary>{t("자세히")}</summary>{#if limitError.html}<Markdown html={limitError.html} />{:else}<p>{limitError.body}</p>{/if}</details>
            {/if}
          </div>
        {:else if v.kind === "recalled"}
          <!-- 같은 폴더의 지난 대화를 참고로 넘겼어요(이슈 138). 누르면 그 대화를 연다 -->
          <div class="recalled" role="group" aria-label={t("참고한 지난 대화")}>
            <span>{t("참고한 지난 대화")}</span>
            {#each v.recalled ?? [] as [rid, name]}
              <button class="link" type="button" title={t("이 대화를 열어요")} onclick={() => openRecalled(rid)}>{name}</button>
            {/each}
          </div>
        {:else if v.kind === "memory"}
          <div class="note memory">{v.body}</div>
        {:else}
          <div class="note">{v.body}</div>
        {/if}
      {/each}

      <!-- 확인을 기다릴 때는 입력창 위 결정 자리(PlanDecide)가 알리므로 진행 줄을 두지 않는다(이슈 431 진단: 같은 대기 표시 5번) -->
      {#if live && last && live.status !== "waiting" && !live.handing}
        <Progress {live} {now} logs={turn.stages} />
      {/if}
    </div>
  </div>
{/if}

<style>
  .ai { align-self: flex-start; max-width: 760px; width: 100%; display: flex; gap: 10px; }
  .avatar { flex: none; margin-top: 2px; }
  .col { display: flex; flex-direction: column; gap: 8px; min-width: 0; flex: 1; }
  .b {
    background: var(--ai-bubble); border: 1px solid transparent;
    border-radius: var(--r-xs) var(--r-xl) var(--r-xl) var(--r-xl); padding: 12px 16px;
  }
  .handed { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 10px; padding: 3px 4px; font-size: var(--fs-small); color: var(--text-2); word-break: keep-all; }
  .recalled { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 10px; font-size: var(--fs-small); color: var(--text-3); word-break: keep-all; }
  .choices { margin-top: 8px; }
  .role { font-size: var(--fs-small); font-weight: 600; color: var(--text-2); display: flex; gap: 6px; align-items: center; margin-bottom: 6px; }
  /* 작업 내역(이슈 431): 상자 없이 조용한 한 줄. 펼치면 왼쪽 선 아래로 */
  .log { font-size: var(--fs-small); color: var(--text-2); }
  .head { width: 100%; display: flex; align-items: center; gap: 8px; padding: 3px 4px; cursor: pointer; border: 0; border-radius: var(--r-sm); background: none; text-align: left; color: inherit; }
  .head:hover { background: var(--surface-hover); }
  .head b { font-weight: 600; color: var(--text-1); flex: none; } /* 눌러 펼치는 줄이라는 것이 보이게 이름은 진하게 */
  .sum { color: var(--text-3); flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .caret { color: var(--text-3); width: 10px; flex: none; display: inline-grid; place-items: center; }
  .items { border-left: 2px solid var(--border); margin: 4px 0 2px 8px; padding: 2px 0 4px 12px; display: flex; flex-direction: column; gap: 4px; }
  .it { display: flex; gap: 8px; align-items: baseline; }
  .it .k { flex: none; width: 64px; color: var(--text-3); }
  .it code { font: var(--fs-tiny)/1.4 "SF Mono", Menlo, Consolas, monospace; color: var(--text-2); overflow-wrap: anywhere; }
  .stage { margin-top: 4px; border-left: 2px solid var(--border); padding: 2px 0 2px 10px; display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; }
  .stage b { color: var(--text-1); font-weight: 600; }
  .meta { color: var(--text-3); }
  .report { border-left: 2px solid var(--border); padding: 6px 0 6px 10px; color: var(--text-1); font-size: var(--fs-body); }
  /* 카드(이슈 431): 테두리 대신 고리 그림자로 면에서 띄운다 */
  /* 상자는 결과(변경 요약)에만(이슈 431 진단 P2): 계획·검토·오류·한도는 AI 말풍선과 같은 면으로 읽힌다 */
  .card { border: 1px solid transparent; border-radius: var(--r-xs) var(--r-xl) var(--r-xl) var(--r-xl); padding: 12px 16px 14px; background: var(--ai-bubble); }
  .card.summary { border-radius: var(--r-lg); background: var(--surface); box-shadow: var(--shadow-card); }
  /* 확인을 기다리는 계획도 보통 카드와 같은 무채색. 기다림은 제목 앞 상태 아이콘이 알린다.
     색 띠·주황 외곽선·주황 제목은 두지 않는다(이슈 377 본문 흐려짐, 이슈 431 사용자: 억지로 색을 쓰지 말 것) */
  .card.plan:not(.done) .role { color: var(--text-1); font-weight: 600; }
  .card.plan.done .role { color: var(--text-2); }
  .card.error .role { color: var(--danger-text); font-size: var(--fs-body); }
  .card.stopped .role { color: var(--text-1); font-size: var(--fs-body); }
  .card.error p, .card.stopped p { margin: 0; }
  .raw { margin-top: 10px; font-size: var(--fs-small); color: var(--text-3); }
  .hint { font-size: var(--fs-small); color: var(--text-3); margin-top: 8px; text-wrap: pretty; }
  .card.review .fixes { margin: 6px 0 0; padding-left: 20px; }
  .card.review .fixes li { margin: 2px 0; }
  .card.review > .link { margin-top: 8px; }
  .planned { margin: 8px 0 0; padding-left: 18px; color: var(--text-2); font-size: var(--fs-small); }
  .planned ul { margin: 0; padding-left: 16px; }
  .planned code { font: var(--fs-tiny)/1.5 "SF Mono", Menlo, Consolas, monospace; overflow-wrap: anywhere; }
  .acts { display: flex; gap: 8px; margin-top: 12px; flex-wrap: wrap; }
  .acts:empty { display: none; }
  .fin { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 8px; word-break: keep-all; }
  .fin b { font-size: var(--fs-section); font-weight: 600; }
  .fin .what { color: var(--text-3); font-size: var(--fs-small); }
  .fin .ok { flex: none; display: grid; place-items: center; width: 18px; height: 18px; border-radius: 50%; background: var(--success); color: var(--surface); }
  .fin .ok :global(svg) { stroke-width: 3; }
  .files { margin: 10px 0 0; padding: 0; list-style: none; border: 1px solid var(--border); border-radius: var(--r-md); }
  .files li { display: flex; align-items: center; gap: 10px; min-width: 0; min-height: 38px; padding: 5px 12px; }
  .files li + li { border-top: 1px solid var(--border); }
  .files :global(svg) { flex: none; color: var(--text-3); }
  .path { min-width: 0; overflow-wrap: anywhere; }
  .kind { flex: none; margin-right: auto; color: var(--text-3); font-size: var(--fs-small); }
  .kind.del { color: var(--danger-text); }
  .files .more { color: var(--text-3); font-size: var(--fs-small); }
  .thumbs { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 10px; }
  .note { font-size: var(--fs-small); color: var(--text-2); white-space: pre-line; padding: 2px 4px; }
  .note.memory { color: var(--success); }
  .first { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .it.think { display: block; }
  .think[open] .first { display: none; }
  .think summary { gap: 8px; align-items: baseline; width: auto; }
  .think summary::before { display: none; }
  .think .first { flex: 1; max-width: none; color: var(--text-2); }
  .think p { margin: -1.4em 0 2px 72px; white-space: pre-line; color: var(--text-2); word-break: keep-all; overflow-wrap: anywhere; }
  .next { margin: 8px 0 0; color: var(--text-2); font-size: var(--fs-small); }
  .review .role.has-fix::before { content: ""; display: inline-block; width: 7px; height: 7px; border-radius: 50%; background: var(--accent); margin-right: 6px; vertical-align: middle; }
</style>
