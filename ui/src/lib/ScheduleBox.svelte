<script lang="ts">
  import More from "./More.svelte";
  import { t, tk } from "../i18n/index.svelte";
  // 정해진 시간마다 같은 요청 돌리기(이슈 159). 이 대화에 예약을 두고, 차례가 되면 읽기만으로 보낸다.
  import { api, errText, type ScheduleJob, type Repeat } from "../app";
  import { ui } from "./store.svelte";
  import Switch from "./Switch.svelte";

  let { id, text: start = "", onclose }: { id: string; text?: string; onclose: () => void } = $props();
  let jobs = $state<ScheduleJob[] | null>(null);
  // svelte-ignore state_referenced_locally
  let text = $state(start);
  let repeat = $state<Repeat>("weekdays");
  let weekday = $state(0);
  let time = $state("09:00");
  let editing = $state<string>("");
  let busy = $state(false);

  const DAYS = [tk("월요일"), tk("화요일"), tk("수요일"), tk("목요일"), tk("금요일"), tk("토요일"), tk("일요일")];
  const REPEATS: { value: Repeat; label: string }[] = [
    { value: "daily", label: tk("매일") },
    { value: "weekdays", label: tk("평일(월~금)") },
    { value: "weekly", label: tk("매주") },
  ];

  $effect(() => {
    api.scheduleList(id).then((j) => (jobs = j)).catch((e) => ui.say(errText(e), true));
  });

  function nextText(sec: number | null) {
    if (!sec) return "";
    const d = new Date(sec * 1000);
    return t("다음: {month}월 {day}일 {hour}:{min}", { month: d.getMonth() + 1, day: d.getDate(), hour: d.getHours(), min: String(d.getMinutes()).padStart(2, "0") });
  }

  function edit(j: ScheduleJob) {
    editing = j.id;
    text = j.text;
    repeat = j.repeat;
    weekday = j.weekday;
    time = `${String(j.hour).padStart(2, "0")}:${String(j.minute).padStart(2, "0")}`;
  }

  function reset() {
    editing = "";
    text = "";
    repeat = "weekdays";
    time = "09:00";
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    const [h, m] = time.split(":").map(Number);
    busy = true;
    try {
      const on = editing ? (jobs?.find((j) => j.id === editing)?.on ?? true) : true;
      jobs = await api.scheduleSave({ id: editing, chat: id, text, repeat, hour: h, minute: m, weekday, on });
      ui.say(editing ? t("예약을 수정했어요.") : t("예약을 두었어요."));
      reset();
    } catch (err) {
      ui.say(errText(err), true);
    } finally {
      busy = false;
    }
  }

  async function toggle(j: ScheduleJob, on: boolean) {
    try {
      jobs = await api.scheduleSave({ id: j.id, chat: id, text: j.text, repeat: j.repeat, hour: j.hour, minute: j.minute, weekday: j.weekday, on });
    } catch (err) {
      ui.say(errText(err), true);
    }
  }

  async function remove(j: ScheduleJob) {
    try {
      jobs = await api.scheduleRemove(j.id, id);
      if (editing === j.id) reset();
    } catch (err) {
      ui.say(errText(err), true);
    }
  }
</script>

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("정해진 시간마다 돌리기")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && onclose()}>
    <h2>{t("정해진 시간마다 돌리기")}</h2>
    <p><More text={t("차례가 되면 이 대화에 같은 요청을 보내고, 끝나면 알려 드려요. 자동으로 도는 요청은 읽기만 해서 파일을 바꾸지 않아요.")} /></p>
    <p class="sub"><More text={t("Calcifer 가 켜져 있을 때만 돌아요. 창을 닫아도 돌게 하려면 설정 › 일반 › '창을 닫으면'을 '늘 남기'로 두세요.")} /></p>

    {#if jobs?.length}
      <div class="list">
        {#each jobs as j (j.id)}
          <div class="job">
            <div class="txt">
              <b>{j.when}</b>
              <span class="body">{j.text}</span>
              {#if j.on && j.next}<small>{nextText(j.next)}</small>{/if}
            </div>
            <Switch label={t("{when} 예약 켜기", { when: j.when })} checked={j.on} onchange={(v) => toggle(j, v)} />
            <button class="btn" type="button" onclick={() => edit(j)}>{t("수정")}</button>
            <button class="btn" type="button" onclick={() => remove(j)}>{t("지우기")}</button>
          </div>
        {/each}
      </div>
    {/if}

    <form class="form" onsubmit={save}>
      <textarea bind:value={text} rows="3" placeholder={t("예: 받은편지함에서 오늘 온 메일을 요약해 줘")} aria-label={t("돌릴 요청")}></textarea>
      <div class="row">
        <select aria-label={t("반복")} bind:value={repeat}>
          {#each REPEATS as r (r.value)}<option value={r.value}>{t(r.label)}</option>{/each}
        </select>
        {#if repeat === "weekly"}
          <select aria-label={t("요일")} bind:value={weekday}>
            {#each DAYS as d, i (d)}<option value={i}>{t(d)}</option>{/each}
          </select>
        {/if}
        <input type="time" aria-label={t("시각")} bind:value={time} required />
      </div>
      <div class="acts">
        {#if editing}<button class="btn" type="button" onclick={reset}>{t("새로 두기")}</button>{/if}
        <button class="btn" type="button" onclick={onclose}>{t("닫기")}</button>
        <button class="btn primary" type="submit" disabled={busy || !text.trim() || !time}>{editing ? t("수정한 대로 두기") : t("예약 두기")}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(600px, 92vw); max-height: 82vh; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; word-break: keep-all; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .sub { font-size: var(--fs-small); color: var(--text-3); }
  .list { display: flex; flex-direction: column; gap: 6px; }
  .job { display: flex; gap: 8px; align-items: center; border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 10px; }
  .job .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .job .body { color: var(--text-2); font-size: var(--fs-small); overflow-wrap: anywhere; }
  .job small { color: var(--text-3); font-size: var(--fs-tiny); }
  .form { display: flex; flex-direction: column; gap: 8px; }
  textarea, select, input { font: inherit; font-size: var(--fs-small); color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 7px 9px; }
  textarea { resize: vertical; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 7px 11px; cursor: pointer; flex: none; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
