#!/bin/bash
# 의존성 자동 점검(2026-12-15 사용자 결정): 알려진 취약점·유지 중단, 허용 라이선스, 내려받는 곳(crates.io 만).
# 설정은 저장소 루트 deny.toml. 저장소 루트에서 실행한다. cargo-deny 가 없으면 설치 방법을 알리고 실패한다.
say() { echo "[check-deps] $*"; }
if ! command -v cargo-deny >/dev/null 2>&1; then
  say "cargo-deny 가 없어요. Fix: cargo install cargo-deny --locked"
  exit 1
fi
if out=$(cargo deny --log-level error check advisories licenses bans sources 2>&1); then
  say "통과"
else
  printf '%s\n' "$out"
  say "의존성 점검에 걸렸어요. Fix: 고친 판으로 올리거나, 쓰지 않는 길이면 deny.toml 에 이유와 함께 예외를 적으세요."
  exit 1
fi
