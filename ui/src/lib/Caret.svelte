<script lang="ts">
  // 접기 표시(▸ ▾): 글자 화살표는 글꼴마다 줄 가운데에서 벗어나 옆 글자·아이콘과 어긋나 보였다(이슈 303).
  // 상자 가운데에 그리는 세모로 바꾼다. 펼치면 아래를 본다.
  let { open = false }: { open?: boolean } = $props();
</script>

<svg class:open viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M3.2 1.8 7.4 5 3.2 8.2z" /></svg>

<style>
  svg { display: block; flex: none; fill: currentColor; }
  svg.open { transform: rotate(90deg); }
</style>
