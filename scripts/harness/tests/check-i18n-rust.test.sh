#!/bin/bash
# check-i18n-rust 시험(이슈 246). 저장소 루트에서: bash scripts/harness/tests/check-i18n-rust.test.sh
# 작업 폴더는 이 폴더 안 .work (임시 폴더를 쓰지 않는다)
here="$(cd "$(dirname "$0")" && pwd)"; ck="$(dirname "$here")/check-i18n-rust.mjs"
work="$here/.work/cir-$$"; rm -rf "$work"; mkdir -p "$work"
trap 'rm -rf "$work"' EXIT
pass=0; fail=0
check() { if eval "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "실패: $1"; fi; }
run() { (cd "$work" && node "$ck" src 2>&1); }
put() { mkdir -p "$work/$(dirname "$1")"; printf '%s' "$2" > "$work/$1"; }
reset() { rm -rf "$work/src"; mkdir -p "$work/src/i18n/en"; }
dict() { put src/i18n/en/a.rs "pub const ENTRIES: &[(&str, &str)] = &[$1];"; }

reset; dict ''; put src/a.rs 'fn f() -> String { "열지 못했어요".into() }'
out=$(run)
check "감싸지 않은 한국어를 잡음" '! run >/dev/null'
check "파일:줄을 알려 줌" 'printf "%s" "$out" | grep -q "src/a.rs:1:"'

reset; dict '("열지 못했어요", "Couldn'"'"'t open it")'; put src/a.rs 'fn f() -> String { tr!("열지 못했어요").into() }'
check "tr! 로 감싸고 사전에 있으면 통과" 'run >/dev/null'

reset; dict ''; put src/a.rs 'fn f() -> String { tr!("{p} 를 열지 못했어요", p = 1) }'
check "사전에 없는 문장을 잡음" 'run | grep -q "영어 사전에 없는"'

reset; dict '("안 씀", "Unused")'; put src/a.rs 'fn f() {}'
check "쓰지 않는 사전 문장을 잡음" 'run | grep -q "쓰지 않는 사전"'

reset; dict ''; put src/a.rs '// 주석 "한국어"
/// 문서 주석 "가"
/* 덩어리 /* 겹친 */ "나" */
fn f() {}'
check "주석은 보지 않음" 'run >/dev/null'

reset; dict ''; put src/a.rs 'fn f() {}
#[cfg(test)]
mod tests {
    #[test]
    fn t() { assert_eq!("가", "가"); }
}'
check "시험 모듈은 보지 않음" 'run >/dev/null'

reset; dict ''; put src/a.rs 'fn f() {}
#[cfg(test)]
mod tests { fn t() {} }
fn g() -> &'"'"'static str { "끝난 뒤 한국어" }'
check "시험 모듈 뒤 코드는 다시 봄" '! run >/dev/null'

reset; dict ''; put src/a.rs 'const STAGE: &str = "구현"; // i18n-ok: 화면과 주고받는 값'
check "i18n-ok 줄은 건너뜀" 'run >/dev/null'

reset; dict ''; put src/a.rs '// i18n-ok-begin: AI 지시
const P: &str = "한국어로 답하세요";
const Q: &str = r#"따옴표 "안" 지시"#;
// i18n-ok-end
fn f() {}'
check "i18n-ok-begin/end 사이는 건너뜀" 'run >/dev/null'

reset; dict ''; put src/a.rs 'const R: &str = r#"원문 "문자열" 한국어"#;'
check "원문 문자열도 잡음" '! run >/dev/null'

reset; dict ''; put src/a.rs 'fn f<'"'"'a>(s: &'"'"'a str) -> char { if s.is_empty() { '"'"'가'"'"' } else { '"'"'\n'"'"' } }'
check "수명·글자 하나는 문자열로 보지 않음" 'run >/dev/null'

reset; put src/i18n/en/a.rs 'pub const ENTRIES: &[(&str, &str)] = &[("가", "A")];'; put src/i18n/en/b.rs 'pub const ENTRIES: &[(&str, &str)] = &[("가", "B")];'
put src/a.rs 'fn f() -> &'"'"'static str { tr!("가") }'
check "사전에 같은 문장이 둘이면 잡음" 'run | grep -q "같은 문장이 또"'

echo "check-i18n-rust 시험: 통과 $pass · 실패 $fail"
[ "$fail" -eq 0 ]
