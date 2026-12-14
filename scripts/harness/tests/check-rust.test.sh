#!/bin/bash
# check-rust.sh 시험(docs/RULES.md 1·4번, 설계서 S1·S2). 저장소 루트에서: bash scripts/harness/tests/check-rust.test.sh
# 작업 폴더는 이 폴더 안 .work (임시 폴더를 쓰지 않는다)
here="$(cd "$(dirname "$0")" && pwd)"; cr="$(dirname "$here")/check-rust.sh"
work="$here/.work/cr-$$"; rm -rf "$work"; mkdir -p "$work"
trap 'rm -rf "$work"' EXIT
pass=0; fail=0
check() { if eval "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "실패: $1"; fi; }
run() { (cd "$work" && bash "$cr" 2>&1); }
put() { mkdir -p "$work/$(dirname "$1")"; printf '%b' "$2" > "$work/$1"; }
reset() { rm -rf "$work"; mkdir -p "$work"; put crates/moru-core/Cargo.toml '[package]\nname = "moru-core"\n\n[dependencies]\nserde = "1"\n'; put crates/moru-core/src/lib.rs 'pub mod paths;\n'; }

reset
check "깨끗하면 통과" 'run >/dev/null'

reset; put crates/moru-core/Cargo.toml '[package]\nname = "moru-core"\n\n[dependencies]\ntauri = "2"\n'
check "엔진이 tauri 에 기대면 잡음(S1)" '! run >/dev/null'

reset; put crates/moru-core/src/run.rs 'use tauri::AppHandle;\n'
check "엔진 코드가 tauri 를 쓰면 잡음(S1)" '! run >/dev/null'
check "파일:줄을 알려 줌" 'run | grep -q "crates/moru-core/src/run.rs:1"'

reset; put crates/moru-core/src/store.rs 'let c = std::process::Command::new("claude");\n'
check "engine.rs 밖에서 프로세스를 띄우면 잡음(S2)" '! run >/dev/null'

reset; put src-tauri/src/lib.rs 'tokio::process::Command::new("codex");\n'
check "앱 쪽에서 프로세스를 띄워도 잡음(S2)" '! run >/dev/null'

reset; put crates/moru-core/src/engine.rs 'let c = tokio::process::Command::new(bin);\n'; put crates/moru-core/src/mcpprobe.rs 'Command::new(cmd)\n'
check "engine.rs·mcpprobe.rs 는 허용(S2)" 'run >/dev/null'

reset; put crates/moru-core/src/store.rs '// Command::new 는 engine.rs 에서만\n'
check "주석은 보지 않음" 'run >/dev/null'

echo "check-rust 시험: 통과 $pass, 실패 $fail"
[ "$fail" -eq 0 ]
