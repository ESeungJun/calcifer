#!/bin/bash
# Rust 구조 규칙 검사(docs/RULES.md 1·4번, 설계서 「구조 규칙 (2.0)」 S1·S2). 저장소 루트에서 실행한다.
#   S1: 엔진(crates/moru-core)은 tauri 에 기대지 않는다. Cargo.toml 의존과 코드의 tauri 사용을 본다.
#   S2: 프로세스(Command::new)는 crates/moru-core/src/engine.rs·mcpprobe.rs 에서만 띄운다.
# 주석(// …)은 보지 않는다. 실패하면 파일:줄 + Fix 를 출력하고 1로 끝난다(CI harness 작업).
core=crates/moru-core
allowed='crates/moru-core/src/(engine|mcpprobe)\.rs'
bad=0
strip() { sed -E 's#//.*$##' "$1"; }

if [ -f "$core/Cargo.toml" ] && grep -nE '^[[:space:]]*tauri([-_][a-z-]+)?[[:space:]]*=' "$core/Cargo.toml" >/dev/null; then
  grep -nE '^[[:space:]]*tauri([-_][a-z-]+)?[[:space:]]*=' "$core/Cargo.toml" | sed "s#^#[check-rust] $core/Cargo.toml:#"
  echo "[check-rust] 엔진이 tauri 에 기대요(S1). Fix: 화면 일은 src-tauri 로 옮기고 엔진은 콜백·채널로 알리세요."
  bad=1
fi

while IFS= read -r f; do
  case "$f" in "$core"/*)
    hits=$(strip "$f" | grep -nE '(^|[^A-Za-z0-9_])tauri(::|_plugin)' )
    if [ -n "$hits" ]; then
      printf '%s\n' "$hits" | sed "s#^#[check-rust] $f:#"
      echo "[check-rust] 엔진 코드가 tauri 를 써요(S1). Fix: src-tauri 에서 감싸세요."
      bad=1
    fi;;
  esac
  if ! printf '%s' "$f" | grep -qE "^$allowed$"; then
    hits=$(strip "$f" | grep -nE 'Command::new[[:space:]]*\(')
    if [ -n "$hits" ]; then
      printf '%s\n' "$hits" | sed "s#^#[check-rust] $f:#"
      echo "[check-rust] engine.rs·mcpprobe.rs 밖에서 프로세스를 띄워요(S2). Fix: engine.rs 의 함수로 옮겨 권한 인자를 한 곳에서 보게 하세요."
      bad=1
    fi
  fi
done < <(find . -name '*.rs' -not -path './target/*' -not -path '*/node_modules/*' -not -path './.work/*' -not -path '*/.work/*' | sed 's#^\./##' | sort)

[ "$bad" -eq 0 ] && echo "[check-rust] 통과"
exit "$bad"
