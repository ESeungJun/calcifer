<script lang="ts">
  // AI 쪽 한 차례: 접힌 작업 내역 + 답 말풍선·변경 계획 카드·변경 요약 카드·안내. 지금 도는 차례면 진행 줄.
  import { api, errText, type Live, type ServiceKind, type View } from "../app";
  import { speaker } from "./speak.svelte";
  import Markdown from "../Markdown.svelte";
  import ServiceIcon from "./ServiceIcon.svelte";
  import StatusIcon from "./StatusIcon.svelte";
  import Thumb from "./Thumb.svelte";
  import { copyText } from "./clipboard";
  import { ui } from "./store.svelte";
  import { upcoming } from "./time";
  import { seconds, stageName, summary, tokens, type AiTurn } from "./turns";
  import DecideBox from "./DecideBox.svelte";
  import SplitCard from "./SplitCard.svelte";
  import { parseRoute, parseSplit, type Part } from "./split";
  import Buddy from "./Buddy.svelte";
  import { t } from "../i18n/index.svelte";

  let {
    id, turn, live = null, last = false, canRevert = false, revertAt = undefined, earlier = [], folderName, onrevert, onrevertto, onchanges, onresend, onlater, onpick, onfork, onsplit, onroute, onwrite, space = false, service = "claude",
  }: {
    id: string; turn: AiTurn; live?: Live | null; last?: boolean; canRevert?: boolean; folderName: string;
    service?: ServiceKind;
    onrevert: () => void;
    /** 바뀐 내용 보기(이슈 206). 없으면 단추를 숨긴다 */
    onchanges?: () => void;
    /** '변경 되돌리기'를 붙일 요약 메시지 자리(#211 리뷰). 없으면 이 차례의 마지막 요약 카드 */
    revertAt?: number | null;
    /** 앞선 변경 시점으로 되돌릴 수 있는 요약 메시지 자리(이슈 210) */
    earlier?: number[];
    /** 그 요약의 변경 전으로 되돌리기(이슈 210) */
    onrevertto?: (msg: number) => void;
    /** 이 차례의 요청을 그대로 다시 보내기(실패·중지·한도 뒤, #120 P1-8) */
    onresend?: () => void;
    /** 여기서 새 대화로·곁가지로 묻기(이슈 130). 일하는 중이면 주지 않는다 */
    onfork?: (upto: number, secret: boolean) => void;
    /** 한도가 풀리는 시각에 다시 보내기 예약(store 가 보낸다) */
    onlater?: (at: number) => void;
    /** 보기 단추를 누르면 그 말을 보낸다(일하는 중이면 없음, #120 P1-3) */
    onpick?: (text: string) => void;
    /** 확인 상자의 '다르게 해 달라고 하기'·'직접 쓰기': 입력창으로 보낸다(이슈 260) */
    onwrite?: () => void;
    /** 나눈 계획의 일을 따로 된 작업 공간에 맡긴다(이슈 145). 일하는 중이거나 작업 공간 안이면 없다 */
    onsplit?: (index: number, parts: Part[]) => Promise<boolean>;
    /** 폴더마다 맡기기(이슈 178). 일하는 중이면 없다 */
    onroute?: (index: number, parts: Part[]) => Promise<boolean>;
    /** 따로 된 작업 공간의 대화(이어받은 계획 카드는 보이지 않게, 이슈 145) */
    space?: boolean;
  } = $props();

  /** 한도 카드 본문: {"service", "resets_at"} */
  function limitOf(v: View): { service: string; at: number | null } {
    try {
      const j = JSON.parse(v.body);
      return { service: j.service ?? t("AI 서비스"), at: typeof j.resets_at === "number" ? j.resets_at : null };
    } catch {
      return { service: t("AI 서비스"), at: null };
    }
  }

  /** 생각 글의 첫 줄(접힌 줄·진행 줄에 보임) */
  function firstLine(text: string): string {
    // 요약된 생각은 '**제목**'·'# 제목' 줄로 시작하기도 해서 꾸밈 기호를 벗긴다
    const line = text.split("\n").find((l) => l.trim())?.trim() ?? "";
    return line.replace(/^#+\s*/, "").replace(/^\*\*(.*)\*\*$/, "$1").replace(/^[*_]+|[*_]+$/g, "");
  }
  /** 아직 일하는 하위 에이전트(이슈 132) */
  const agents = $derived(live?.activities.filter((a) => a.kind === "에이전트" && !a.done) ?? []); // i18n-ok: 엔진이 보내는 작업 종류와 비교

  const scheduled = $derived(ui.resume[id] ?? null);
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
  const waiting = $derived(!!live && live.status === "waiting");

  let answering = $state<boolean | null>(null);
  /** 계획에 적힌 지울 파일까지 허락하는지(이슈 140). 기본은 허락하지 않음 */
  let allowDelete = $state(false);
  /** 계획에 적힌 명령을 돌려도 되는지(이슈 150). 기본은 허락하지 않음 */
  let allowRun = $state(false);
  /** 시작 단추 이름: 허락하지 않은 것(지우기·명령)을 단추에서도 알 수 있게(리뷰) */
  function startLabel(v: View): string {
    const noDelete = !!v.deletes?.length && !allowDelete;
    const noRun = !!v.runs?.length && !allowRun;
    if (noDelete && noRun) return t("지우기·명령 없이 시작");
    if (noDelete) return t("지우지 않고 시작");
    if (noRun) return t("명령 없이 시작");
    return t("변경 시작");
  }
  /** 시작 선택지 설명: 체크한 허락을 한 줄로(이슈 260) */
  function allowNote(v: View): string {
    const d = v.deletes?.length && allowDelete ? v.deletes.length : 0;
    const r = v.runs?.length && allowRun ? v.runs.length : 0;
    if (d && r) return t("파일 {files} 지우기와 명령 {cmds} 실행까지 허락해요.", { files: t("{n}개", { n: d }), cmds: t("{n}개", { n: r }) });
    if (d) return t("파일 {n}개 지우기까지 허락해요.", { n: d });
    if (r) return t("명령 {n}개 실행까지 허락해요.", { n: r });
    return t("계획대로 파일을 바꿔요.");
  }
  /** 검토 결과 카드에서 펼친 보고서(이슈 149) */
  let openReview = $state<number | null>(null);
  /** 검토가 꼽은 고칠 것을 그대로 고쳐 달라는 요청 글 */
  function fixRequest(fixes: string[]): string {
    return t("검토에서 나온 고칠 것을 고쳐 줘.\n{list}", { list: fixes.map((f) => `- ${f}`).join("\n") });
  }
  // 계획이 바뀌면(다시 보내기로 같은 자리에 새 계획) 체크를 다시 끈다
  const planKey = $derived.by(() => {
    const p = lastPlan >= 0 ? turn.shown[lastPlan] : null;
    return p ? `${p.index}\n${p.at}\n${p.body}\n${(p.deletes ?? []).join("\n")}\n${(p.runs ?? []).map((r) => r.cmd).join("\n")}` : "";
  });
  $effect(() => {
    void planKey;
    allowDelete = false;
    allowRun = false;
  });
  async function answer(yes: boolean) {
    if (answering !== null) return; // 두 번 눌러 두 번 보내지 않게
    answering = yes;
    try {
      await api.confirm(id, yes, yes && allowDelete, yes && allowRun);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      answering = null;
    }
  }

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

  const copy = (text: string) => copyText(text, t("답을 복사했어요."));
  // 답을 폴더에 .md 로 저장(이슈 128). 글은 엔진이 기록에서 읽는다
  async function saveAnswer(index: number) {
    try {
      const name = await api.saveAnswer(id, index);
      ui.say(t("'{name}' 파일로 저장했어요.", { name }));
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  function openRecalled(rid: string) {
    if (ui.rows.some((r) => r.id === rid)) ui.open(rid);
    else ui.say(t("그 대화를 찾지 못했어요. 지웠을 수 있어요."), true);
  }

  /** 작업 내역의 단계 한 줄: 끝·실패, 걸린 시간, 토큰 */
  function stageMeta(log: { failed: boolean; seconds: number; tokens?: number | null }): string {
    const time = seconds(log.seconds);
    if (log.tokens) {
      const tok = tokens(log.tokens);
      return log.failed ? t("실패 ({time}, 토큰 {tokens})", { time, tokens: tok }) : t("끝 ({time}, 토큰 {tokens})", { time, tokens: tok });
    }
    return log.failed ? t("실패 ({time})", { time }) : t("끝 ({time})", { time });
  }
</script>

{#if turn.stages.length || turn.shown.length || live}
  <div class="ai">
    <span class="avatar"><ServiceIcon kind={service} /></span>
    <div class="col">
      {#if turn.stages.length}
        <div class="log">
          <button class="head" type="button" onclick={() => (open = !open)} aria-expanded={open}>
            <span class="caret">{open ? "▾" : "▸"}</span><b>{t("작업 내역")}</b><span class="sum">{summary(turn.stages)}</span>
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
                        <summary><span class="k">{t("생각")}</span><span class="first">{firstLine(it.detail)}</span></summary>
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
                    <span class="meta">{stageMeta(st.log)}</span>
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
            <div class="acts-mini">
              <button class="link" type="button" onclick={() => copy(v.body)}>{t("복사")}</button>
              {#if speaker.ok}
                {@const key = `${id}:${v.index}`}
                <button class="link" type="button" aria-pressed={speaker.now === key} title={t("이 답을 소리 내어 읽어요")}
                  onclick={() => speaker.toggle(key, v.html, v.body)}>{speaker.now === key ? t("듣기 멈추기") : t("소리로 듣기")}</button>
              {/if}
              <button class="link" type="button" title={t("이 답을 '{folder}' 폴더에 .md 파일로 저장해요. 같은 이름이 있으면 새 이름으로 저장해요.", { folder: folderName })}
                onclick={() => saveAnswer(v.index)}>{t("파일로 저장")}</button>
              {#if onfork}
                <button class="link" type="button" title={t("이 답까지 이어받은 임시 대화를 열어요. 원래 대화에는 남지 않고, 탭을 닫으면 사라져요.")}
                  onclick={() => onfork(v.index, true)}>{t("곁가지로 묻기")}</button>
                <button class="link" type="button" title={t("이 답까지 이어받은 새 대화를 열어요. 원래 대화는 그대로예요.")}
                  onclick={() => onfork(v.index, false)}>{t("여기서 새 대화로")}</button>
              {/if}
            </div>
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
            {@const opts = [...v.choices.map((c) => ({ label: c })), { label: t("직접 쓰기"), desc: t("보기에 없으면 입력창에 적어 주세요") }]}
            <div class="choices">
              <DecideBox label={t("보기")} title={t("하나를 골라 주세요")} options={opts} disabled={!onpick} active={!waiting && !!onpick}
                onpick={(k) => (k < v.choices!.length ? onpick?.(v.choices![k]) : onwrite?.())} />
            </div>
          {/if}
        {:else if v.kind === "plan"}
          {@const asking = waiting && last && i === lastPlan}
          <div class="card plan" class:done={!asking}>
            <div class="role"><StatusIcon status={asking ? "waiting" : "none"} />{asking ? t("변경 계획, 확인해 주세요") : t("변경 계획")}</div>
            <div class="lead">{t("'{folder}' 폴더의 파일을 바꿀게요.", { folder: folderName })}</div>
            {#if v.html}<Markdown html={v.html} />{/if}
            {#if asking && ui.prefs.confirm === "trust" && (v.deletes?.length || v.runs?.length)}
              <div class="hint">{v.deletes?.length && v.runs?.length ? t("믿고 맡기기여도 지우기·명령은 꼭 여쭤봐요.") : v.deletes?.length ? t("믿고 맡기기여도 파일을 지울 때는 꼭 여쭤봐요.") : t("믿고 맡기기여도 명령을 실행할 때는 꼭 여쭤봐요.")}</div>
            {/if}
            {#if v.deletes?.length}
              <!-- 지울 파일(이슈 140): 5개까지 보이고 나머지는 접는다. 체크 줄은 목록 밖에 둬서 늘 보이게 -->
              <div class="dels" class:done={!asking}>
                <div class="dh">{t("지울 파일 {n}개", { n: v.deletes.length })}</div>
                <ul>{#each v.deletes.slice(0, 5) as d (d)}<li>{d}</li>{/each}</ul>
                {#if v.deletes.length > 5}
                  <details><summary>{t("나머지 {n}개 보기", { n: v.deletes.length - 5 })}</summary>
                    <ul>{#each v.deletes.slice(5) as d (d)}<li>{d}</li>{/each}</ul>
                  </details>
                {/if}
              </div>
              {#if asking && live?.note}
                <div class="hint">{t("변경 전 사본이 없어서 이번에는 파일을 지우지 않아요. 필요하면 끝난 뒤 직접 지워 주세요.")}</div>
              {:else if asking}
                <label class="allow"><input type="checkbox" bind:checked={allowDelete} /> {t("이 파일들을 지워도 돼요")}</label>
                <div class="hint">{t("체크하면 바꾸기가 끝난 뒤 Calcifer 가 지워요(되돌리기로 살릴 수 있어요). 체크하지 않으면 남겨요.")}</div>
              {/if}
            {/if}
            {#if v.runs?.length}
              <!-- 실행할 명령(이슈 150): 무엇을 하는지 쉬운 말을 먼저, 실제 명령도 같은 크기로. 허락은 지우기와 따로 -->
              <div class="runs" class:done={!asking}>
                <div class="rh">{t("실행할 명령 {n}개", { n: v.runs.length })}</div>
                <ul>
                  {#each v.runs as r (r.cmd)}
                    <li><span class="why">{r.why || t("무엇을 하는지 설명이 없어요. 모르면 체크하지 마세요.")}</span><code>{r.cmd}</code></li>
                  {/each}
                </ul>
                {#if v.runs_dropped}<div class="hint">{t("안전을 위해 뺀 명령 {n}개는 실행하지 않아요(지우기·전역 설치·서버 띄우기·이어 붙인 명령 등).", { n: v.runs_dropped })}</div>{/if}
              </div>
              {#if asking && service === "gemini"}
                <div class="hint">{t("Gemini CLI 에서는 명령을 실행하지 않아요. 파일만 바꿔요. 명령까지 돌리려면 Claude Code 나 Codex 를 골라 주세요.")}</div>
              {:else if asking}
                <label class="allow"><input type="checkbox" bind:checked={allowRun} /> {v.runs.length > 1 ? t("이 명령들을 실행해도 돼요") : t("이 명령을 실행해도 돼요")}</label>
                <div class="hint">
                  {#if service === "codex"}
                    {t("Codex 는 명령을 하나하나 막지 못해요. 목록은 AI 에게 지시로 전하고, 이 폴더 밖 파일 바꾸기와 인터넷이 막혀요. 그래서 의존성 설치는 Claude Code 에서만 돼요. 체크하지 않으면 명령을 실행하지 말라고 전해요.")}
                  {:else}
                    {t("명령은 AI 가 이번에 만든 코드를 실행할 수 있어요. 그래도 이 폴더 밖 파일은 바꾸지 못해요. 의존성 설치처럼 인터넷은 쓸 수 있어요. 목록에 없는 명령은 막고, 명령을 실행하는 동안에는 연결한 도구를 쓰지 않아요. 체크하지 않으면 확인 명령 없이 파일만 바꿔요.")}
                  {/if}
                  {#if live?.note}{t("변경 전 사본이 없어서 명령이 바꾼 것도 되돌릴 수 없어요.")}{/if}
                </div>
              {/if}
            {:else if v.runs_dropped}
              <div class="hint">{t("계획에 있던 명령 {n}개는 안전을 위해 실행하지 않아요(지우기·전역 설치·서버 띄우기·이어 붙인 명령 등).", { n: v.runs_dropped })}</div>
            {/if}
            {#if asking && live}
              <div class="hint">
                {t("단계: {steps}. 단계마다 AI 가 따로 일해서 시간과 사용량이 더 들어요.", { steps: live.plan.join(" → ") })}
                {live.note || t("바꾸기 전 사본을 보관해서 끝난 뒤 되돌릴 수 있어요.")}
              </div>
              <!-- 허락 상자(이슈 260): 무엇을 정하는지 한 줄, 번호 선택지, 숫자·↑↓·Enter·Esc -->
              <DecideBox title={t("이대로 바꿀까요?")} cancel={1} disabled={answering !== null}
                options={[
                  { label: answering === true ? t("시작하는 중") : startLabel(v), primary: true, desc: allowNote(v) },
                  { label: t("그대로 두기"), desc: t("아무 파일도 바꾸지 않아요.") },
                  { label: t("다르게 해 달라고 하기"), desc: t("그대로 둔 뒤 입력창에서 바라는 점을 적어 주세요.") },
                ]}
                onpick={(k) => (k === 0 ? answer(true) : k === 1 ? answer(false) : answer(false).then(() => onwrite?.()))} />
            {/if}
          </div>
        {:else if v.kind === "review"}
          <!-- 검토 결과(이슈 149): 고칠 것을 목록으로, 마지막 차례면 한 번에 고쳐 달라고 보낼 수 있다 -->
          <div class="card review">
            <div class="role" class:has-fix={v.fixes?.length}>{v.fixes?.length ? t("검토 결과: 고칠 것 {n}건", { n: v.fixes.length + (v.fixes_left ?? 0) }) : t("검토 결과")}</div>
            {#if v.fixes?.length}
              <ul class="fixes">{#each v.fixes as f}<li>{f}</li>{/each}</ul>
              {#if v.fixes_left}<div class="hint">{t("그 밖에 {n}건은 보고서에 있어요.", { n: v.fixes_left })}</div>{/if}
              {#if last}
                <div class="acts">
                  <button class="btn" type="button" disabled={!onpick} title={onpick ? undefined : t("지금 일이 끝나면 누를 수 있어요")}
                    onclick={() => onpick?.(fixRequest(v.fixes ?? []))}>{t("모두 고쳐 달라고 하기")}</button>
                </div>
                <div class="hint">
                  {ui.prefs.confirm === "trust"
                    ? t("목록을 새 요청으로 보내요(바로 고쳐요). 고치고 나면 지금 변경은 '변경 되돌리기'로 돌릴 수 없어요.")
                    : t("목록을 새 요청으로 보내요(계획을 먼저 보여 드려요). 고치고 나면 지금 변경은 '변경 되돌리기'로 돌릴 수 없어요.")}
                </div>
              {/if}
            {:else}
              <div>{t("목록으로 정리된 고칠 것은 없어요. 자세한 내용은 '보고서 보기'에서 확인해 주세요.")}</div>
            {/if}
            {#if v.html}
              <button class="link" type="button" aria-expanded={openReview === i} onclick={() => (openReview = openReview === i ? null : i)}>{openReview === i ? t("보고서 접기") : t("보고서 보기")}</button>
              {#if openReview === i}<div class="report"><Markdown html={v.html} /></div>{/if}
            {/if}
          </div>
        {:else if v.kind === "summary"}
          <div class="card">
            <div class="role"><StatusIcon status="unread" />{t("변경 요약")}</div>
            <div>{v.head}</div>
            {#if v.changes.length}
              <div class="files">
                {#each v.changes as c}
                  <div class="f"><span class="tag {c.tag}">{tag(c.tag)}</span><code>{c.path}</code></div>
                {/each}
                {#if v.more}<div class="f more">{v.more}</div>{/if}
              </div>
            {/if}
            {#if v.files.some((f) => f.image)}
              <div class="thumbs">
                {#each v.files.filter((f) => f.image) as f}<Thumb {id} file={f} size={96} />{/each}
              </div>
            {/if}
            <div class="acts">
              {#each v.files.filter((f) => f.page) as f}
                <button class="btn" type="button" onclick={() => openPage(f.path)}>{t("{name} 미리보기", { name: f.name })}</button>
              {/each}
              {#if i === lastSummary}
                <button class="btn" type="button" onclick={() => ui.share(id)}>{t("결과 공유")}</button>
              {/if}
              {#if canRevert && (revertAt === undefined ? i === lastSummary : v.index === revertAt)}
                {#if onchanges}<button class="btn" type="button" onclick={onchanges}>{t("바뀐 내용 보기")}</button>{/if}
                <button class="btn" type="button" onclick={onrevert}>{t("변경 되돌리기")}</button>
              {:else if onrevertto && earlier.includes(v.index)}
                <button class="btn" type="button" onclick={() => onrevertto(v.index)}>{t("이 변경 전으로 되돌리기")}</button>
              {/if}
            </div>
          </div>
        {:else if v.kind === "error"}
          {#if !hasLimit}
            <div class="card error">
              <!-- i18n-ok: 엔진이 보내는 단계 이름과 비교 -->
              <div class="role">{v.title === "요청 확인 실패" ? t("요청을 처리하지 못했어요") : t("{stage} 단계가 끝나지 않았어요", { stage: stageName(v.title) })}</div>
              {#if v.html}<Markdown html={v.html} />{:else}<p>{v.body}</p>{/if}
              {#if canRevert}<p class="next">{t("바뀐 파일은 '변경 되돌리기'로 되돌릴 수 있어요.")}</p>{/if}
              {#if last && onresend}
                <div class="acts"><button class="btn" type="button" onclick={onresend}>{t("같은 요청 다시 보내기")}</button></div>
              {/if}
            </div>
          {/if}
        {:else if v.kind === "limit"}
          {@const lim = limitOf(v)}
          <div class="card limit">
            <div class="role">{t("{service} 사용량 한도", { service: lim.service })}</div>
            {#if lim.at && lim.at > now}
              <p class="when">{t("{when}에 풀려요.", { when: upcoming(lim.at, now) })}</p>
            {:else if lim.at}
              <p class="when">{t("한도가 풀렸어요. 다시 보내 보세요.")}</p>
            {:else}
              <p class="when">{t("언제 풀리는지 알 수 없어요. 잠시 뒤 다시 보내 보세요.")}</p>
            {/if}
            {#if last && onresend}
              {#if scheduled}
                <p class="hint">{t("{when}에 이 요청을 다시 보내요. 파일은 그때 상태 그대로 두고 보내요.", { when: upcoming(scheduled, now) })}</p>
                <p class="hint">{t("Calcifer 를 끄면 예약이 사라지고, 컴퓨터가 잠들어 있으면 깨어난 뒤 보내요.")}</p>
                <div class="acts"><button class="btn" type="button" onclick={() => ui.cancelResume(id)}>{t("예약 취소")}</button></div>
              {:else}
                <div class="acts">
                  {#if lim.at && lim.at > now}
                    {#if onlater}<button class="btn primary" type="button" onclick={() => lim.at && onlater(lim.at)}>{t("풀리면 다시 보내기")}</button>{/if}
                  {/if}
                  <button class="btn" type="button" onclick={onresend}>{t("지금 다시 보내기")}</button>
                </div>
                <p class="hint">{t("다른 AI 로 보내려면 입력창 아래에서 서비스를 바꾸고 '지금 다시 보내기'를 눌러 주세요.")}</p>
              {/if}
            {/if}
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

      {#if live && last}
        <div class="running" role="status">
          {#if ui.prefs.buddy ?? true}<Buddy status={live.status} />{:else}<StatusIcon status={live.status} />{/if}
          {#if live.status === "waiting"}
            <span>{t("변경을 시작할지 확인해 주세요")}</span>
          {:else if live.status === "queued"}
            <span>{t("같은 폴더를 쓰는 다른 대화가 끝나면 시작해요")}</span>
          {:else}
            <span>{live.steps ? t("{step}/{steps} {stage} 중", { step: live.step, steps: live.steps, stage: stageName(live.stage) }) : t("{stage} 중", { stage: stageName(live.stage) })}</span>
            {#if live.activities.length}
              {@const a = live.activities[live.activities.length - 1]}
              <!-- i18n-ok: 엔진이 보내는 작업 종류와 비교 -->
              {#if a.kind === "생각"}
                <span class="steps">{t("생각하는 중")} <span class="first">{firstLine(a.detail)}</span></span>
              {:else}
                <span class="steps">{a.kind} <code>{a.detail}</code></span>
              {/if}
            {/if}
            <span class="steps" aria-hidden="true">{seconds(Math.max(0, Math.round(now - live.started)))}</span>
          {/if}
        </div>
        {#if live.status === "running" && agents.length}
          <!-- 일을 나눠 맡은 하위 에이전트 중 아직 일하는 것(이슈 132) -->
          <div class="agents">
            <b>{t("일하는 도우미 {n}", { n: agents.length })}</b>
            <ul>
              {#each agents as a}<li>{a.detail || t("도우미")}</li>{/each}
            </ul>
          </div>
        {/if}
      {/if}
    </div>
  </div>
{/if}

<style>
  .ai { align-self: flex-start; max-width: 760px; width: 100%; display: flex; gap: 10px; }
  .avatar { flex: none; margin-top: 2px; }
  .col { display: flex; flex-direction: column; gap: 8px; min-width: 0; flex: 1; }
  .b {
    background: var(--ai-bubble); border: 1px solid var(--border);
    border-radius: var(--r-xs) var(--r-xl) var(--r-xl) var(--r-xl); padding: 12px 16px;
  }
  .recalled { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 10px; font-size: var(--fs-small); color: var(--text-3); word-break: keep-all; }
  .acts-mini { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 2px 12px; margin-top: 4px; }
  .choices { margin-top: 8px; }
  .role { font-size: var(--fs-small); font-weight: 600; color: var(--text-2); display: flex; gap: 6px; align-items: center; margin-bottom: 6px; }
  .log { border: 1px solid var(--border); border-radius: var(--r-lg); background: var(--bg); font-size: var(--fs-small); color: var(--text-2); }
  .head { width: 100%; display: flex; align-items: center; gap: 8px; padding: 7px 12px; cursor: pointer; border: 0; background: none; text-align: left; color: inherit; }
  .head b { font-weight: 600; color: var(--text-1); flex: none; }
  .sum { color: var(--text-3); flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .caret { color: var(--text-3); width: 10px; flex: none; }
  .items { border-top: 1px solid var(--border); padding: 6px 12px 10px; display: flex; flex-direction: column; gap: 4px; }
  .it { display: flex; gap: 8px; align-items: baseline; }
  .it .k { flex: none; width: 64px; color: var(--text-3); }
  .it code, .steps code, .f code { font: var(--fs-tiny)/1.4 "SF Mono", Menlo, Consolas, monospace; color: var(--text-2); overflow-wrap: anywhere; }
  .stage { margin-top: 4px; border-left: 2px solid var(--border); padding: 2px 0 2px 10px; display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; }
  .stage b { color: var(--text-1); font-weight: 600; }
  .meta { color: var(--text-3); }
  .report { border-left: 2px solid var(--border); padding: 6px 0 6px 10px; color: var(--text-1); font-size: var(--fs-body); }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); cursor: pointer; font-size: var(--fs-small); }
  .card { border: 1px solid var(--border); border-radius: var(--r-lg); padding: 12px 16px 14px; background: var(--surface); }
  .card.plan { border-color: var(--accent); background: var(--accent-soft); }
  .card.plan.done { border-color: var(--border); background: var(--surface); }
  .card.plan .role { color: var(--accent-text); }
  .card.plan.done .role { color: var(--text-2); }
  .card.error { border-color: var(--danger); }
  .card.error .role { color: var(--danger); }
  .card.limit { border-color: var(--accent); }
  .raw { margin-top: 10px; font-size: var(--fs-small); color: var(--text-3); }
  .raw summary { cursor: pointer; }
  .when { margin: 0; font-weight: 500; word-break: keep-all; }
  .lead { margin-bottom: 6px; }
  .hint { font-size: var(--fs-small); color: var(--text-3); margin-top: 8px; text-wrap: pretty; }
  .card.review .fixes { margin: 6px 0 0; padding-left: 20px; }
  .card.review .fixes li { margin: 2px 0; }
  .card.review > .link { margin-top: 8px; }
  .dels { margin-top: 10px; border-left: 3px solid var(--danger); border-radius: var(--r-xs); padding: 6px 10px; background: var(--danger-soft); }
  .dels.done { border-left-color: var(--border); background: var(--surface); }
  .dels .dh { font-weight: 600; color: var(--danger-text); }
  .dels.done .dh { color: var(--text-2); }
  .dels ul { margin: 4px 0 0; padding-left: 18px; }
  .dels li { overflow-wrap: anywhere; min-width: 5em; font-size: var(--fs-small); }
  .dels summary { cursor: pointer; font-size: var(--fs-small); color: var(--text-2); margin-top: 4px; }
  .runs { margin-top: 10px; border-left: 3px solid var(--accent); border-radius: var(--r-xs); padding: 6px 10px; background: var(--accent-soft); }
  .runs.done { border-left-color: var(--border); background: var(--surface); }
  .runs .rh { font-weight: 600; color: var(--accent-text); }
  .runs.done .rh { color: var(--text-2); }
  .runs ul { margin: 4px 0 0; padding-left: 18px; }
  .runs li { margin: 4px 0; font-size: var(--fs-small); word-break: keep-all; }
  .runs .why { display: block; color: var(--text-1); }
  .runs code { display: block; color: var(--text-1); font: var(--fs-small)/1.5 "SF Mono", Menlo, Consolas, monospace; overflow-wrap: anywhere; min-width: 5em; }
  .allow { display: flex; gap: 6px; align-items: center; margin-top: 8px; cursor: pointer; font-weight: 500; }
  .allow input { accent-color: var(--accent); }
  .acts { display: flex; gap: 8px; margin-top: 12px; flex-wrap: wrap; }
  .acts:empty { display: none; }
  .btn {
    font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface);
    border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer;
  }
  .btn:hover { background: var(--surface-hover); }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn.primary:hover { background: var(--primary-hover); }
  .files { display: flex; flex-direction: column; gap: 4px; margin-top: 6px; }
  .f { display: flex; gap: 8px; align-items: center; min-width: 0; }
  .f.more { color: var(--text-3); font-size: var(--fs-small); }
  .tag { font-size: var(--fs-tiny); font-weight: 600; border-radius: var(--r-xs); padding: 1px 6px; flex: none; }
  .tag.new { background: var(--accent-soft); color: var(--accent-text); }
  .tag.mod { background: var(--surface-hover); color: var(--text-2); }
  .tag.del { background: var(--surface-hover); color: var(--danger); }
  .thumbs { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 10px; }
  .note { font-size: var(--fs-small); color: var(--text-2); white-space: pre-line; padding: 2px 4px; }
  .note.memory { color: var(--success); }
  .running { display: flex; align-items: center; gap: 8px; color: var(--accent-text); font-size: var(--fs-small); flex-wrap: wrap; }
  .steps { color: var(--text-3); }
  .first { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; max-width: 46ch; display: inline-block; vertical-align: bottom; }
  .it.think { display: block; }
  .think[open] .first { display: none; }
  .think summary { display: flex; gap: 8px; align-items: baseline; cursor: pointer; list-style: none; }
  .think summary::-webkit-details-marker { display: none; }
  .think .first { flex: 1; max-width: none; color: var(--text-2); }
  .think p { margin: -1.4em 0 2px 72px; white-space: pre-line; color: var(--text-2); word-break: keep-all; overflow-wrap: anywhere; }
  .agents { font-size: var(--fs-small); color: var(--text-2); padding-left: 24px; }
  .agents b { font-weight: 600; }
  .agents ul { margin: 2px 0 0; padding-left: 18px; }
  .next { margin: 8px 0 0; color: var(--text-2); font-size: var(--fs-small); }
  .review .role.has-fix::before { content: ""; display: inline-block; width: 7px; height: 7px; border-radius: 50%; background: var(--accent); margin-right: 6px; vertical-align: middle; }
</style>
