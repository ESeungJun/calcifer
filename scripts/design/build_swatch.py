"""theme.py 토큰을 그대로 읽어 디자인 견본(docs/design/견본.html)을 만든다.

세 절: Foundations(팔레트·의미 토큰·글자·간격·모서리) · Components(상태별) · Screens(scripts/design/screens.py 캡처)
사용: python scripts/design/build_swatch.py   (theme.py 를 고치면 다시 돌려 함께 커밋)
"""
import html
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
import theme  # noqa: E402

C, P, T, S, R = theme.LIGHT, theme.PALETTE, theme.TYPE, theme.SPACE, theme.RADIUS
OUT = ROOT/"docs/design/견본.html"


def swatches(table, note=None):
    cells = []
    for name, value in table.items():
        sub = f"<small>{html.escape(note[name])}</small>" if note and name in note else ""
        cells.append(f'<figure><i style="background:{value}"></i><figcaption><b>{name}</b><code>{value}</code>{sub}</figcaption></figure>')
    return '<div class="grid">'+"".join(cells)+"</div>"


def origin(table=None):
    back = {v: k for k, v in P.items()}
    return {k: back.get(v, "") for k, v in (table or C).items()}


def variables(c):
    return (f"--bg:{c['bg']};--side:{c['sidebar']};--hover:{c['surface-hover']};--sel:{c['surface-selected']};"
            f"--bubble:{c['bubble']};--border:{c['border']};--border2:{c['border-strong']};--t1:{c['text-1']};--t2:{c['text-2']};"
            f"--t3:{c['text-3']};--primary:{c['primary']};--primary2:{c['primary-hover']};--pdis:{c['primary-disabled']};"
            f"--accent:{c['accent']};--accentt:{c['accent-text']};--soft:{c['accent-soft']};--danger:{c['danger']};"
            f"--on:{c['text-on-primary']};--control:{c['control']};--conon:{c['control-on']};--oncon:{c['text-on-control']};"
            f"--focus:{c['focus']};--surface:{c['surface']}")


def contrast_rows():
    rows = []
    for fg, backs in theme.READABLE:
        for bg in backs:
            light, dark = (theme.contrast(t[fg], t[bg]) for t in (theme.LIGHT, theme.DARK))
            rows.append(f"<tr><td><code>{fg}</code> / <code>{bg}</code></td><td>{light:.1f}:1</td><td>{dark:.1f}:1</td></tr>")
    for fg, backs in theme.VISIBLE:  # 글자가 아닌 UI 는 3:1 기준
        for bg in backs:
            light, dark = (theme.contrast(t[fg], t[bg]) for t in (theme.LIGHT, theme.DARK))
            rows.append(f"<tr><td><code>{fg}</code> / <code>{bg}</code> (3:1)</td><td>{light:.1f}:1</td><td>{dark:.1f}:1</td></tr>")
    return "<table><tr><th>글자 / 배경</th><th>밝게</th><th>어둡게</th></tr>" + "".join(rows) + "</table>"


def type_rows():
    rows = []
    for name, (size, weight) in T.items():
        rows.append(f'<tr><td><code>{name}</code></td><td>{size}px / {weight}</td>'
                    f'<td style="font-size:{size}px;font-weight:{weight}">무엇을 만들어 볼까요? Moru</td></tr>')
    return "<table>"+"".join(rows)+"</table>"


def scale(table, unit="px", shape=False):
    out = []
    for name, value in table.items():
        style = (f"width:56px;height:32px;border-radius:{value}px" if shape else f"width:{value*4}px;height:12px")
        out.append(f'<div class="row"><code>{name}</code><span>{value}{unit}</span><i class="bar" style="{style}"></i></div>')
    return "".join(out)


def page():
    css = f"""
:root{{{variables(theme.LIGHT)}}}
@media (prefers-color-scheme:dark){{:root{{{variables(theme.DARK)}}}}}
*{{box-sizing:border-box}} body{{margin:0;font-family:{",".join(repr(f) for f in theme.FONTS)},sans-serif;color:var(--t1);
background:var(--bg);word-break:keep-all;font-size:{T['body'][0]}px}}
main{{max-width:1080px;margin:0 auto;padding:40px 28px 80px}} h1{{font-size:26px;letter-spacing:-.5px;margin:0 0 6px}}
h2{{margin:56px 0 8px;font-size:20px;border-top:1px solid var(--border);padding-top:28px}} h3{{font-size:15px;margin:28px 0 10px;color:var(--t2)}}
p.lead{{color:var(--t2);margin:0}} nav a{{color:var(--t2);margin-right:16px}} code{{font-size:12px;color:var(--t2)}}
.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:12px}}
figure{{margin:0;border:1px solid var(--border);border-radius:{R['lg']}px;overflow:hidden}}
figure i{{display:block;height:56px;border-bottom:1px solid var(--border)}} figcaption{{padding:8px 10px;display:grid;gap:2px}}
figcaption small{{color:var(--t3);font-size:11px}} table{{border-collapse:collapse;width:100%}}
td{{border-bottom:1px solid var(--border);padding:10px 8px;vertical-align:middle}} td:first-child{{width:110px}} td:nth-child(2){{width:110px;color:var(--t2)}}
.row{{display:flex;align-items:center;gap:14px;margin:8px 0}} .row code{{width:60px}} .row span{{width:50px;color:var(--t2)}}
.bar{{display:inline-block;background:var(--sel);border:1px solid var(--border2)}}
.comp{{display:flex;flex-wrap:wrap;gap:14px;align-items:center;padding:18px;border:1px solid var(--border);border-radius:{R['lg']}px;margin-bottom:10px}}
.comp>em{{width:100%;font-style:normal;color:var(--t3);font-size:12px}}
.btn{{font:inherit;font-size:{T['label'][0]}px;font-weight:{T['label'][1]};padding:7px 12px;border-radius:{R['md']}px;border:1px solid var(--border);background:var(--bg);color:var(--t1)}}
.btn.hover{{background:var(--hover)}} .btn.press{{background:var(--sel)}} .btn.dis{{color:var(--t3)}}
.ghost{{border-color:transparent;background:transparent;color:var(--t2)}} .ghost.hover{{background:var(--hover);color:var(--t1)}}
.chip{{border-radius:{R['pill']}px;padding:6px 14px}}
.send{{width:34px;height:34px;border-radius:17px;border:0;background:var(--primary);color:var(--on);font-weight:700;font-size:16px}}
.send.hover{{background:var(--primary2)}} .send.dis{{background:var(--pdis)}}
.combo{{color:var(--t2);font-size:{T['label'][0]}px;padding:5px 9px;border-radius:{R['md']}px}} .combo.hover{{background:var(--hover);color:var(--t1)}}
.combo::after{{content:"⌄";margin-left:10px;color:var(--t3)}}
.input{{border:1px solid var(--border);border-radius:{R['md']}px;padding:7px 10px;color:var(--t3);width:200px}} .input.focus{{border-color:var(--focus);color:var(--t1)}}
.ctl{{display:inline-flex;align-items:center;gap:8px;margin-right:14px}} .box{{width:14px;height:14px;border:1px solid var(--control);border-radius:{R['xs']}px;background:var(--surface);display:inline-flex;align-items:center;justify-content:center;box-sizing:content-box}}
.box.hover{{border-color:var(--focus)}} .box.on{{background:var(--conon);border-color:var(--conon);color:var(--oncon);font-size:10px;font-weight:700}} .box.dis{{border-color:var(--border);background:var(--hover)}} .box.ondis{{background:var(--control);border-color:var(--control);color:var(--oncon);font-size:10px}} .ctl.focus{{color:var(--accentt)}}
.radio{{border-radius:50%}} .radio.on{{background:var(--oncon);border:5px solid var(--conon);width:6px;height:6px}} .ctl.dis{{color:var(--t3)}}
.area{{border:1px solid var(--border);border-radius:{R['md']}px;padding:6px;width:200px;height:40px;background:var(--surface);color:var(--t1)}} .area.focus{{border-color:var(--focus)}}
.card{{width:204px;height:84px;border:1px solid var(--border);border-radius:{R['lg']}px;padding:12px 16px}} .card b{{display:block;font-size:15px;font-weight:600;margin-bottom:4px}}
.card small{{color:var(--t3);font-size:12px}} .card.hover{{background:var(--hover);border-color:var(--border2)}}
.item{{width:208px;padding:8px 10px;border-radius:{R['md']}px;background:var(--side)}} .item.hover{{background:var(--hover)}} .item.sel{{background:var(--sel)}}
.bubble{{background:var(--bubble);border-radius:{R['xl']}px;padding:10px 14px;max-width:420px}}
.meta{{color:var(--t3);font-size:12px;text-align:right;max-width:420px}}
.report{{border:1px solid var(--border);border-radius:{R['lg']}px;padding:12px 16px;width:420px}} .report b{{display:block;color:var(--t2);font-size:13px;font-weight:500;margin-bottom:6px}}
.report.plan{{border-color:var(--accent);background:var(--soft)}} .report.error{{border-color:var(--danger)}}
.status{{font-size:12px;color:var(--t2)}} .status.busy{{color:var(--accentt)}} .status.error{{color:var(--danger)}}
.notice{{background:var(--soft);border:1px solid var(--accent);border-radius:{R['lg']}px;padding:12px 16px;display:grid;gap:6px;max-width:640px}}
.notice b{{font-size:15px;font-weight:600}} .notice span{{color:var(--t2)}} .cmd{{font-family:Menlo,Consolas,monospace;font-size:13px;color:var(--t1);background:var(--bg);border:1px solid var(--border);border-radius:{R['sm']}px;padding:6px 10px}}
.shots{{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:16px}} .shots img{{width:100%;border:1px solid var(--border);border-radius:{R['lg']}px;cursor:zoom-in}}
.shots p{{color:var(--t2);font-size:13px;margin:6px 2px 0}}
"""
    shots = [("화면_1_첫화면.png", "첫 화면(1080×720, 대화 없음)"),
             ("화면_2_대화중.png", "대화 중: 내 요청 말풍선, 답변, 변경 계획 카드, 진행 줄"),
             ("화면_3_작은창.png", "가장 작은 창(890×570), 긴 폴더 이름, 초안 입력")]
    body = f"""
<main>
<h1>Moru 디자인 견본</h1>
<p class="lead">theme.py 토큰을 그대로 읽어 만든 페이지예요. 값을 바꾸려면 theme.py → 이 견본(build_swatch.py) → DESIGN_SYSTEM.md 순서로 함께 고쳐요.</p>
<nav><a href="#foundations">Foundations</a><a href="#components">Components</a><a href="#screens">Screens</a></nav>

<h2 id="foundations">1. Foundations</h2>
<h3>원시 팔레트</h3>{swatches(P)}
<h3>의미 토큰: 밝게 (화면 코드는 이 이름만 써요)</h3>{swatches(theme.LIGHT, origin(theme.LIGHT))}
<h3>의미 토큰: 어둡게 (설정 → 화면 테마, #50)</h3>{swatches(theme.DARK, origin(theme.DARK))}
<h3>배경 대비 (글자 4.5:1, 컨트롤·초점 3:1 이상, test_theme)</h3>{contrast_rows()}
<p class="lead">이 페이지는 컴퓨터가 어두운 모드면 어두운 토큰으로 보여요.</p>
<h3>글자</h3>{type_rows()}
<h3>간격</h3>{scale(S)}
<h3>모서리</h3>{scale(R, shape=True)}

<h2 id="components">2. Components</h2>
<div class="comp"><em>버튼 (기본 · 호버 · 눌림 · 비활성)</em><button class="btn">+   새 대화</button><button class="btn hover">+   새 대화</button><button class="btn press">+   새 대화</button><button class="btn dis">+   새 대화</button></div>
<div class="comp"><em>고스트 버튼 (기본 · 호버)</em><button class="btn ghost">답변 복사</button><button class="btn ghost hover">답변 복사</button></div>
<div class="comp"><em>폴더 칩</em><button class="btn chip">카페-메뉴판   ▾</button><button class="btn chip hover">카페-메뉴판   ▾</button></div>
<div class="comp"><em>보내기·중지 (기본 · 호버 · 비활성)</em><button class="send">↑</button><button class="send hover">↑</button><button class="send dis">↑</button><button class="send">■</button></div>
<div class="comp"><em>선택 상자 (기본 · 호버)</em><span class="combo">Claude Code</span><span class="combo hover">기본 모델</span><span class="combo">자동</span></div>
<div class="comp"><em>입력 (기본 · 포커스)</em><span class="input">대화 검색</span><span class="input focus">카페</span></div>
<div class="comp"><em>여러 줄 입력 (기본 · 포커스)</em><div class="area">만들고 싶은 일</div><div class="area focus">매주 엑셀 합치기</div></div>
<div class="comp"><em>체크 상자 (기본 · 호버 · 선택 · 포커스 · 비활성 · 선택+비활성)</em><span class="ctl"><span class="box"></span>기억</span><span class="ctl"><span class="box hover"></span>기억</span><span class="ctl"><span class="box on">✓</span>기억</span><span class="ctl focus"><span class="box on">✓</span>포커스</span><span class="ctl dis"><span class="box dis"></span>기억</span><span class="ctl dis"><span class="box ondis">✓</span>기억</span></div>
<div class="comp"><em>라디오 (기본 · 호버 · 선택 · 비활성)</em><span class="ctl"><span class="box radio"></span>밝게</span><span class="ctl"><span class="box radio hover"></span>밝게</span><span class="ctl"><span class="box radio on"></span>어둡게</span><span class="ctl dis"><span class="box radio dis"></span>비활성</span></div>
<div class="comp"><em>추천 카드 (기본 · 호버)</em><div class="card"><b>웹사이트 만들기</b><small>가게 메뉴와 위치를 보여 주는 페이지</small></div><div class="card hover"><b>반복 업무 줄이기</b><small>매주 하는 정리와 정산을 자동으로</small></div></div>
<div class="comp"><em>대화 목록 행 (기본 · 호버 · 선택)</em><div class="item">카페 메뉴판 웹페이지</div><div class="item hover">매주 정산 자동화</div><div class="item sel">폴더 설명 듣기</div></div>
<div class="comp" style="display:block"><em>대화: 내 요청 말풍선 + 설정</em><div style="display:flex;flex-direction:column;align-items:flex-end;gap:4px"><div class="bubble">동네 카페 메뉴판을 웹페이지로 만들고 싶어.</div><div class="meta">Claude Code, 기본 모델, 자동</div></div></div>
<div class="comp"><em>보고 카드 (단계 보고 · 변경 계획 · 오류)</em><div class="report"><b>보안 검토</b>입력 검증: 확인. 비밀 값 노출 없음.</div><div class="report plan"><b>변경 계획</b>index.html 과 style.css 두 파일을 새로 만들어요.</div><div class="report error"><b>오류</b>로그인과 모델 설정을 확인하세요.</div></div>
<div class="comp" style="display:block"><em>안내 띠 (로그인 필요)</em><div class="notice"><b>Claude Code에 로그인이 필요해요</b><span>터미널을 열어 아래 명령을 붙여 넣고 Enter를 눌러 주세요.<br>브라우저에서 로그인을 마치면 '다시 확인'을 눌러 주세요.</span><code class="cmd">claude auth login</code><div><button class="btn">명령 복사</button> <button class="btn">터미널 여는 법</button> <button class="btn">다시 확인</button></div></div></div>
<div class="comp"><em>진행 줄 (대기 · 진행 · 오류)</em><span class="status">파일을 바꾸기 전에 먼저 물어볼게요.</span><span class="status busy">2/3  구현 진행 중</span><span class="status error">일부 단계가 실패했어요.</span></div>

<h2 id="screens">3. Screens</h2>
<div class="shots">{"".join(f'<div><img class="zm-t" src="screens/{f}" alt="{d}"><p>{d}</p></div>' for f, d in shots)}</div>
</main>"""
    zoom = (ROOT/"scripts/design/zoom.html").read_text(encoding="utf8")
    return f'<!DOCTYPE html><html lang="ko"><head><meta charset="utf-8"><title>Moru 디자인 견본</title><style>{css}</style></head><body>{body}{zoom}</body></html>'


if __name__ == "__main__":
    OUT.write_text(page(), encoding="utf8")
    print("ok", OUT.relative_to(ROOT))
