// 창에 끌어다 놓은 파일 받기(F16). 대화와 새 대화 화면이 함께 쓴다. 돌려주는 함수를 부르면 그만 받는다
export function onFileDrop(add: (paths: string[]) => void): () => void {
  let off: (() => void) | undefined;
  let gone = false;
  import("@tauri-apps/api/webview")
    .then(({ getCurrentWebview }) => getCurrentWebview().onDragDropEvent((e) => e.payload.type === "drop" && add(e.payload.paths)))
    .then((u) => (gone ? u() : (off = u)))
    .catch(() => {});
  return () => {
    gone = true;
    off?.();
  };
}
