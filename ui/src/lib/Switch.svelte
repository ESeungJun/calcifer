<script lang="ts">
  // 켜기·끄기 스위치. 크기를 고정 값으로 둬서 줄 높이·글자 크기에 따라 모양이 깨지지 않게 한다.
  let { checked, label, onchange, disabled = false }: {
    checked: boolean; label: string; onchange: (on: boolean) => void; disabled?: boolean;
  } = $props();
</script>

<button class="sw" class:on={checked} type="button" role="switch" aria-checked={checked} aria-label={label} {disabled}
  onclick={() => onchange(!checked)}>
  <span class="knob"></span>
</button>

<style>
  .sw {
    position: relative; flex: none; width: 36px; height: 20px; padding: 0; border: 0; border-radius: 10px;
    background: var(--border-strong); cursor: pointer; transition: background .15s;
  }
  .sw.on { background: var(--accent); }
  .sw:disabled { opacity: .5; cursor: default; }
  .sw:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .knob {
    position: absolute; top: 2px; left: 2px; width: 16px; height: 16px; border-radius: 50%;
    background: var(--surface); box-shadow: 0 1px 2px color-mix(in srgb, var(--text-1) 25%, transparent);
    transition: transform .15s;
  }
  .sw.on .knob { transform: translateX(16px); }
  @media (prefers-reduced-motion: reduce) { .sw, .knob { transition: none; } }
</style>
