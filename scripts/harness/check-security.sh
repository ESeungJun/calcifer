#!/bin/bash
# 웹뷰 보안 기본값 검사(docs/RULES.md 9·12번, 설계서 S6·「신뢰 경계」). 저장소 루트에서 실행한다.
#   S6: 화면에 HTML 을 넣는 {@html} 은 ui/src/Markdown.svelte 에서만(markdown.rs 를 거친 결과만 넣는 곳).
#       ui/src 에서 innerHTML·outerHTML 대입·insertAdjacentHTML 은 쓰지 않는다.
#   CSP: 꺼 두지 않고(null 금지), unsafe-eval 과 바깥 주소(http·https://…)를 넣지 않는다.
#   권한: capabilities 의 permissions 는 아래 허용 목록 안에서만, remote(바깥 사이트에 IPC 열기)는 금지.
#         권한을 더하려면 이 목록과 설계서 「신뢰 경계」를 같이 고친다(PR 에서 보이게).
# 실패하면 파일:줄 + Fix 를 출력하고 1로 끝난다(CI harness 작업).
# 화면이 쓰는 core 권한만. core:default·core:tray·core:menu 는 화면이 메뉴 막대·앱 메뉴를 바꿀 수 있어 열지 않는다(보안 리뷰 #155)
allow_perms='core:app:default core:event:default core:image:default core:path:default core:resources:default core:webview:default core:window:default'
markdown='ui/src/Markdown.svelte'
bad=0
say() { echo "[check-security] $*"; }

if [ -d ui/src ]; then
  while IFS= read -r f; do
    [ "$f" = "$markdown" ] && continue
    hits=$(grep -nE '\{@html' "$f")
    [ -n "$hits" ] && { printf '%s\n' "$hits" | sed "s#^#[check-security] $f:#"; say "{@html} 은 $markdown 에서만 써요(S6). Fix: AI 답은 markdown.rs 를 거친 HTML 을 Markdown 컴포넌트로 넘기세요."; bad=1; }
  done < <(find ui/src -name '*.svelte' | sort)
  while IFS= read -r f; do
    hits=$(grep -nE '(inner|outer)HTML[[:space:]]*\+?=|insertAdjacentHTML' "$f")
    [ -n "$hits" ] && { printf '%s\n' "$hits" | sed "s#^#[check-security] $f:#"; say "HTML 을 직접 넣지 않아요(S6). Fix: 글자는 Svelte 보간 {…} 으로, AI 답은 Markdown 컴포넌트로."; bad=1; }
  done < <(find ui/src \( -name '*.ts' -o -name '*.svelte' -o -name '*.js' \) -not -name '*.test.ts' | sort)
fi

conf=src-tauri/tauri.conf.json
if [ -f "$conf" ]; then
  csp=$(python3 -c 'import json,sys; c=json.load(open(sys.argv[1])); v=c.get("app",{}).get("security",{}).get("csp"); print("" if v is None else (v if isinstance(v,str) else json.dumps(v)))' "$conf")
  if [ -z "$csp" ]; then
    say "$conf: CSP 가 꺼져 있어요. Fix: app.security.csp 를 'self' 위주로 채우세요."; bad=1
  else
    printf '%s' "$csp" | grep -q "unsafe-eval" && { say "$conf: CSP 에 unsafe-eval 이 있어요. Fix: 빼세요."; bad=1; }
    printf '%s' "$csp" | grep -qE 'https?://[^ ;]*' && printf '%s' "$csp" | grep -oE 'https?://[^ ;]*' | grep -vqE '^http://ipc\.localhost$' && { say "$conf: CSP 에 바깥 주소가 있어요($(printf '%s' "$csp" | grep -oE 'https?://[^ ;]*' | grep -vE '^http://ipc\.localhost$' | head -1)). Fix: 앱 안 자원만 쓰세요."; bad=1; }
  fi
fi

for f in src-tauri/capabilities/*.json; do
  [ -f "$f" ] || continue
  out=$(python3 - "$f" "$allow_perms" <<'PY'
import json, sys
c = json.load(open(sys.argv[1])); allow = set(sys.argv[2].split())
if "remote" in c: print("remote 권한은 쓰지 않아요")
for p in c.get("permissions", []):
    name = p if isinstance(p, str) else p.get("identifier", "?")
    if name not in allow: print(f"허용 목록 밖 권한: {name}")
PY
)
  [ -n "$out" ] && { printf '%s\n' "$out" | sed "s#^#[check-security] $f: #"; say "Fix: 꼭 필요하면 check-security.sh 의 allow_perms 와 설계서 「신뢰 경계」를 같이 고치세요."; bad=1; }
done

[ "$bad" -eq 0 ] && say "통과"
exit "$bad"
