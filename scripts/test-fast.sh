#!/usr/bin/env bash
# 빠른 검사(약 35초). Claude Code 턴이 끝날 때 keel test-gate 훅이 돌리고, 실패하면 다시 고치게 한다.
# 로그인·앱 실행 없이 명령 하나로 끝나는 것만 둔다: 화면 타입 검사 → 화면 시험 → 규칙·토큰·기능 지도 검사 → 엔진 컴파일.
# 느린 것(cargo test·clippy·화면 캡처 pnpm shots)은 CI 와 작업 끝 점검에서 돌린다.
set -euo pipefail
cd "$(dirname "$0")/.."
step() { echo "▶ $1"; }
step "화면 타입 검사 (svelte-check)"
pnpm exec svelte-check --threshold error --output human
step "화면 시험 (vitest)"
pnpm test
step "하네스 검사 (scripts/harness/check-*.sh)"
for f in scripts/harness/check-*.sh; do
  bash "$f" || { echo "실패: $f"; exit 1; }
done
step "엔진 컴파일 (cargo check)"
cargo check --workspace -q
echo "빠른 검사 통과"
