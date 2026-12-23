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
reset() { rm -rf "$work"; mkdir -p "$work"; put crates/calcifer-core/Cargo.toml '[package]\nname = "calcifer-core"\n\n[dependencies]\nserde = "1"\n'; put crates/calcifer-core/src/lib.rs 'pub mod paths;\n'; }

reset
check "깨끗하면 통과" 'run >/dev/null'

reset; put crates/calcifer-core/Cargo.toml '[package]\nname = "calcifer-core"\n\n[dependencies]\ntauri = "2"\n'
check "엔진이 tauri 에 기대면 잡음(S1)" '! run >/dev/null'

reset; put crates/calcifer-core/src/run.rs 'use tauri::AppHandle;\n'
check "엔진 코드가 tauri 를 쓰면 잡음(S1)" '! run >/dev/null'
check "파일:줄을 알려 줌" 'run | grep -q "crates/calcifer-core/src/run.rs:1"'

reset; put crates/calcifer-core/src/store.rs 'let c = std::process::Command::new("claude");\n'
check "engine.rs 밖에서 프로세스를 띄우면 잡음(S2)" '! run >/dev/null'

reset; put src-tauri/src/lib.rs 'tokio::process::Command::new("codex");\n'
check "앱 쪽에서 프로세스를 띄워도 잡음(S2)" '! run >/dev/null'

reset; put crates/calcifer-core/src/engine/proc.rs 'let c = tokio::process::Command::new(bin);\nlet p = c.spawn()?;\n'
check "engine/proc.rs 는 허용(S2)" 'run >/dev/null'
for f in engine.rs engine/run.rs mcpprobe.rs gitview.rs; do
  reset; put "crates/calcifer-core/src/$f" 'let c = Command::new(exe);\n'
  check "$f 에서 명령을 직접 만들면 잡음(S2, 이슈 430)" '! run >/dev/null'
done
reset; put crates/calcifer-core/src/cloud.rs 'let p = cmd\n    .spawn()?;\n'
check "공용 띄우기를 거치지 않으면 잡음(S2, 이슈 430)" '! run >/dev/null'
reset; put crates/calcifer-core/src/cloud.rs 'let o = timeout(limit, cmd.output()).await;\n'
check "묶음을 끝내지 못하는 .output() 도 잡음(S2, 이슈 430)" '! run >/dev/null'
reset; put crates/calcifer-core/src/cloud.rs 'let p = engine::spawn(&mut cmd)?;\ntokio::spawn(async {});\n'
check "공용 띄우기와 tokio::spawn 은 허용" 'run >/dev/null'

reset; put crates/calcifer-core/src/store.rs '// Command::new 는 engine.rs 에서만\n'
check "주석은 보지 않음" 'run >/dev/null'

reset; put crates/calcifer-core/src/store.rs 'use std::process::Command as Cmd;\nlet c = Cmd::new("claude");\n'
check "별칭으로 가져와도 잡음(S2)" '! run >/dev/null'

reset; put crates/calcifer-core/src/store.rs 'let u = "https://x"; let c = std::process::Command::new("claude");\n'
check "같은 줄 문자열 속 // 뒤도 봄(S2)" '! run >/dev/null'

reset; put src-tauri/Cargo.toml '[dependencies]\ntauri-plugin-shell = "2"\n'
check "shell 플러그인 의존을 잡음(S2)" '! run >/dev/null'

reset; put crates/calcifer-core/Cargo.toml '[package]\nname = "calcifer-core"\n\n[dependencies]\ntauri.workspace = true\n'
check "tauri.workspace 표기도 잡음(S1)" '! run >/dev/null'

reset; put crates/calcifer-core/Cargo.toml '[package]\nname = "calcifer-core"\n\n[dependencies.tauri]\nversion = "2"\n'
check "[dependencies.tauri] 표도 잡음(S1)" '! run >/dev/null'

reset; put crates/calcifer-core/Cargo.toml '[package]\nname = "calcifer-core"\n\n[dependencies]\nui = { package = "tauri", version = "2" }\n'
check "package = \"tauri\" 이름 바꾸기도 잡음(S1)" '! run >/dev/null'

reset; put crates/calcifer-core/src/store.rs '/* 예: Command::new("claude") */\nlet s = "tauri::Manager 는 쓰지 않음";\n'
check "블록 주석·문자열은 보지 않음" 'run >/dev/null'

reset; put crates/calcifer-core/src/engine/procs.rs 'let c = Command::new(exe);\n'
check "이름이 비슷한 다른 파일은 잡음(S2)" '! run >/dev/null'

reset; put crates/calcifer-core/tests/fake_cli.rs 'let c = std::process::Command::new(fake);\n'
check "엔진 통합 시험(tests/)은 허용(S2)" 'run >/dev/null'

echo "check-rust 시험: 통과 $pass, 실패 $fail"
[ "$fail" -eq 0 ]
