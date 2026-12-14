<script lang="ts">
  // P0 빈 창: 확정 시안의 틀(왼쪽 목록·위쪽 탭 줄·대화 영역)만 놓는다. 기능은 P1 부터.
  import { appInfo } from "./app";

  let version = $state("");
  appInfo()
    .then((info) => (version = info.version))
    .catch(() => (version = ""));
</script>

<div class="win">
  <aside class="side">
    <div class="brand"><span class="logo" aria-hidden="true"></span>Moru</div>
    <button class="btn" type="button" disabled>+ 새 대화</button>
    <div class="empty-list">아직 대화가 없어요.</div>
    <div class="ver">
      <span data-testid="version">{version ? `Moru ${version}` : "Moru"}</span>
    </div>
  </aside>
  <main class="main">
    <div class="tabs" role="tablist" aria-label="열린 대화"></div>
    <section class="welcome">
      <h1>무엇을 도와드릴까요?</h1>
      <p>폴더를 고르고 하고 싶은 일을 적으면 AI 가 그 폴더에서 일해요.</p>
    </section>
  </main>
</div>

<style>
  .win { display: flex; height: 100%; }
  .side {
    width: 236px; flex: none; display: flex; flex-direction: column; gap: 8px;
    padding: 16px 12px 12px; background: var(--sidebar); border-right: 1px solid var(--border);
  }
  .brand { display: flex; align-items: center; gap: 8px; padding: 0 6px 12px; font-weight: 700; font-size: var(--fs-window); }
  .logo { position: relative; width: 22px; height: 22px; border-radius: var(--r-sm); background: var(--primary); }
  .logo::after {
    content: ""; position: absolute; right: 4px; top: 4px; width: 5px; height: 5px;
    border-radius: 50%; background: var(--accent);
  }
  .btn {
    padding: 9px 12px; border: 1px solid var(--border); border-radius: var(--r-md);
    background: var(--surface); font-weight: 500; font-size: var(--fs-small); cursor: pointer;
  }
  .btn:disabled { color: var(--text-3); cursor: default; }
  .empty-list { flex: 1; padding: 8px 6px; color: var(--text-3); font-size: var(--fs-small); }
  .ver { padding: 6px 6px 0; border-top: 1px solid var(--border); color: var(--text-3); font-size: var(--fs-small); }
  .main { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  /* 탭 줄은 대화 영역과 면 색·아래 선으로 나눈다(#99) */
  .tabs { height: 42px; flex: none; background: var(--tabbar); border-bottom: 1px solid var(--border); }
  .welcome { margin: auto; max-width: 480px; padding: 24px; text-align: center; }
  .welcome h1 { margin: 0 0 8px; font-size: var(--fs-title); text-wrap: balance; }
  .welcome p { margin: 0; color: var(--text-2); text-wrap: pretty; }
</style>
