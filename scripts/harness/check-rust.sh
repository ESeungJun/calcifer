#!/bin/bash
# Rust 구조 규칙 검사(docs/RULES.md 10·11번, 설계서 「구조 규칙 (2.0)」 S1·S2). 저장소 루트에서 실행한다.
#   S1: 엔진(crates/calcifer-core)은 tauri 에 기대지 않는다.
#       Cargo.toml 의 모든 표기(tauri = …, tauri.workspace, [dependencies.tauri], package = "tauri")와
#       cargo 가 있으면 `cargo tree` 로 간접 의존까지, 코드의 tauri:: 사용을 본다.
#   S2: 프로세스를 만들고(process::Command) 띄우는(.spawn()·.output()) 곳은 crates/calcifer-core/src/engine/proc.rs 와 엔진 통합 시험(tests/)뿐(이슈 430).
#       별칭 가져오기(use … Command as X)도 process::Command 낱말로 잡는다. 형만 필요하면 engine::Command. shell 플러그인 의존은 어디서든 금지.
# 주석(//, /* */)은 보지 않고, 문자열 속 // 는 주석으로 보지 않는다. 실패하면 파일:줄 + Fix 를 출력하고 1로 끝난다.
core=crates/calcifer-core
allowed='^crates/calcifer-core/(src/engine/proc\.rs|tests/.*)$'
bad=0
say() { echo "[check-rust] $*"; }

# 줄 수는 그대로 두고 주석과 문자열 안쪽만 비운다(줄 번호가 맞게). 문자열 안의 // 와 tauri:: 를 보지 않게.
clean() {
  awk '
    { out = ""; s = $0; i = 1; n = length(s)
      while (i <= n) {
        c = substr(s, i, 1); d = substr(s, i, 2)
        if (inb) { if (d == "*/") { inb = 0; i += 2 } else i++; continue }
        if (ins) { if (c == "\\") { i += 2; continue } if (c == "\"") { ins = 0; out = out c } i++; continue }
        if (d == "/*") { inb = 1; i += 2; continue }
        if (d == "//") break
        if (c == "\"") { ins = 1; out = out c; i++; continue }
        out = out c; i++
      }
      print out }' "./$1"
}

tauri_dep='^[[:space:]]*(tauri([-_][a-z-]+)?[[:space:]]*(\.|=)|\[([a-z-]+\.)?dependencies\.tauri([-_][a-z-]+)?\]|.*package[[:space:]]*=[[:space:]]*"tauri)'
if [ -f "$core/Cargo.toml" ]; then
  hits=$(grep -nE "$tauri_dep" "$core/Cargo.toml")
  if [ -n "$hits" ]; then
    printf '%s\n' "$hits" | sed "s#^#[check-rust] $core/Cargo.toml:#"
    say "엔진이 tauri 에 기대요(S1). Fix: 화면 일은 src-tauri 로 옮기고 엔진은 콜백·채널로 알리세요."
    bad=1
  elif [ -f Cargo.lock ] && command -v cargo >/dev/null && cargo metadata --no-deps --format-version 1 >/dev/null 2>&1; then
    if cargo tree -p calcifer-core -e normal,build --prefix none 2>/dev/null | grep -qE '^tauri( |-)'; then
      cargo tree -p calcifer-core -e normal,build -i tauri 2>/dev/null | head -5 | sed 's#^#[check-rust] #'
      say "엔진이 다른 크레이트를 거쳐 tauri 에 기대요(S1). Fix: 그 의존을 src-tauri 쪽으로 옮기세요."
      bad=1
    fi
  fi
fi

while IFS= read -r f; do
  case "$f" in "$core"/*)
    hits=$(clean "$f" | grep -nE '(^|[^A-Za-z0-9_])tauri(::|_plugin)')
    if [ -n "$hits" ]; then
      printf '%s\n' "$hits" | sed "s#^#[check-rust] $f:#"
      say "엔진 코드가 tauri 를 써요(S1). Fix: src-tauri 에서 감싸세요."
      bad=1
    fi;;
  esac
  if ! printf '%s' "$f" | grep -qE "$allowed"; then
    hits=$(clean "$f" | grep -nE 'process::Command|Command::new[[:space:]]*\(|\.(spawn|output)\(\)')
    if [ -n "$hits" ]; then
      printf '%s\n' "$hits" | sed "s#^#[check-rust] $f:#"
      say "engine/proc.rs 밖에서 프로세스를 띄워요(S2). Fix: engine 의 command·plain_command·std_command 로 만들고 spawn·output_within 으로 띄우세요(묶어 끝내기·시간 제한·창 숨김이 함께 돼요)."
      bad=1
    fi
  fi
done < <(find . -name '*.rs' -not -path './target/*' -not -path '*/node_modules/*' -not -path '*/.work/*' | sed 's#^\./##' | sort)

while IFS= read -r f; do
  hits=$(grep -nE '^[[:space:]]*tauri-plugin-shell|dependencies\.tauri-plugin-shell|package[[:space:]]*=[[:space:]]*"tauri-plugin-shell' "$f")
  if [ -n "$hits" ]; then
    printf '%s\n' "$hits" | sed "s#^#[check-rust] $f:#"
    say "shell 플러그인은 쓰지 않아요(S2). Fix: 프로세스는 engine 에서만 띄우세요."
    bad=1
  fi
done < <(find . -name Cargo.toml -not -path './target/*' -not -path '*/.work/*' | sed 's#^\./##' | sort)

[ "$bad" -eq 0 ] && say "통과"
exit "$bad"
