// 이슈 482. 다시 그리기: node ~/.claude/skills/doc-diagrams/scripts/render.mjs docs/diagrams/다른AI점검.mjs docs/images
export default [{
  name: "cross-check", type: "custom", title: "다른 AI 가 안전 점검하는 흐름",
  shape: "만들기가 끝나면 판단에서 갈라져 고른 AI 나 만든 AI 가 점검하고, 고른 AI 가 찾은 것이 있을 때만 만든 AI 에게 되물은 뒤 한 카드로 모인다",
  labels: { new: "새로 하는 일", base: "지금 있는 일" },
  boxes: [
    { id: "build", at: [0, 0], kind: "base", title: "다 만듦", sub: "만든 AI" },
    { id: "can", at: [1, 0], role: "q", title: "고른 다른 AI 를 쓸 수 있나?", sub: "설정·정책·한도·로그인" },
    { id: "other", at: [2, 0], kind: "new", title: "고른 AI 가 점검", sub: "읽기만" },
    { id: "found", at: [3, 0], role: "q", title: "수정할 것이 있나?" },
    { id: "ask", at: [4, 0], kind: "new", title: "만든 AI 에게 의견 묻기", sub: "읽기만, 한 번" },
    { id: "same", at: [1, 1.3], kind: "base", title: "만든 AI 가 점검", sub: "까닭을 카드에 적음" },
    { id: "card", at: [3, 2.3], role: "end", title: "검토 결과 카드", sub: "갈린 것은 사용자가 고름" },
  ],
  lines: [
    { from: "build", to: "can" },
    { from: "can", to: "other", k: "ok", label: "예" },
    { from: "can", to: "same", k: "skip", label: "아니요", fromSide: "bottom", toSide: "top" },
    { from: "other", to: "same", k: "err", label: "도중에 실패", fromSide: "bottom", toSide: "right" },
    { from: "other", to: "found" },
    { from: "found", to: "ask", k: "ok", label: "있음" },
    { from: "found", to: "card", k: "skip", label: "없음", fromSide: "bottom", toSide: "top" },
    { from: "ask", to: "card", fromSide: "bottom", toSide: "right" },
    { from: "same", to: "card", fromSide: "bottom", toSide: "left" },
  ],
}];
