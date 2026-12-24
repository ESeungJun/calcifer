#!/bin/bash
# README 그림과 데모 영상 만들기(이슈 477, 493). 화면이나 버전이 바뀐 릴리스 전에 저장소 루트에서 돌린다.
#   bash scripts/release/readme-media.sh [작업 폴더]     기본 .work/readme-media
# 장면은 scripts/verify/scenes/readme.mjs(모두 지어낸 자료). 만든 것은 docs/images·docs/video 를 덮어쓴다.
# 휴대폰 그림(phone.png)은 만들지 않는다: 휴대폰 화면을 고쳤을 때만 scripts/verify/phone-shots.mjs 로 다시 찍는다.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
out="${1:-.work/readme-media}"
size=1200x750
bg=0xe7e5df # 창 둘레 여백 색
mkdir -p "$out"
pnpm -s shots README --size "$size" --out "$out" >"$out/shots.log" 2>&1 || { tail -20 "$out/shots.log" >&2; exit 1; }

shot() { echo "$out/README-$1-$2_$size.png"; }
fit="fps=30,scale=1520:-2:flags=lanczos,settb=AVTB"
media() { # 말(ko·en), 파일 이름 꼬리
  local l=$1 tail=$2
  # 계획 → 고름 → 진행 → 결과 → 바뀐 내용을 겹쳐 넘긴다
  ffmpeg -y -loglevel error \
    -loop 1 -t 2.0 -i "$(shot 1계획 "$l")" -loop 1 -t 1.4 -i "$(shot 1고름 "$l")" -loop 1 -t 1.9 -i "$(shot 2진행 "$l")" \
    -loop 1 -t 2.4 -i "$(shot 3결과 "$l")" -loop 1 -t 3.4 -i "$(shot 4바뀐내용 "$l")" \
    -filter_complex "[0]${fit}[a];[1]${fit}[b];[2]${fit}[c];[3]${fit}[d];[4]${fit}[e];[a][b]xfade=duration=0.15:offset=1.85[x];[x][c]xfade=duration=0.3:offset=2.95[y];[y][d]xfade=duration=0.3:offset=4.55[z];[z][e]xfade=duration=0.3:offset=6.65,pad=1600:1030:40:40:color=$bg,format=yuv420p" \
    -c:v libx264 -crf 20 -preset slow -movflags +faststart "docs/video/demo$tail.mp4"
  ffmpeg -y -loglevel error -i "docs/video/demo$tail.mp4" \
    -vf "fps=12,scale=1000:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" \
    -loop 0 "docs/images/demo$tail.gif"
  ffmpeg -y -loglevel error -i "$(shot 연결 "$l")" -vf "scale=1520:-2:flags=lanczos,pad=1600:1030:40:40:color=$bg" \
    -frames:v 1 -update 1 "docs/images/connect$tail.png"
}
media ko -ko
media en ""
ls -l docs/images/demo*.gif docs/images/connect*.png docs/video/demo*.mp4
