// 미리보기 창에 넣는 도구줄(이슈 141). 이 컴퓨터 안 주소(127.0.0.1·localhost)의 맨 위 문서에서만 돈다.
// 앱 명령은 부르지 않는다(이 창에는 권한이 없음). 고른 곳은 calcifer-pick:// 로 이동을 시도해 알리고,
// Rust 의 on_navigation 이 그 이동을 막고 내용을 메인 창 입력칸으로 넘긴다.
// - 요청에는 앱이 켤 때 넣은 열쇠(KEY)를 싣는다. 페이지 스크립트는 이 함수 안쪽 변수를 읽지 못해 요청을 꾸밀 수 없다.
// - 문서 시작에 돌므로, 페이지가 바꿔치기하기 전의 내장 함수를 먼저 잡아 둔다.
// - 이벤트 손잡이도 문서 시작에 걸어, 페이지가 건 손잡이보다 먼저 불린다. 도구줄은 문서가 읽힌 뒤 그린다.
(() => {
  if (window.top !== window) return;
  if (!/^(127\.0\.0\.1|localhost|\[::1\])$/.test(location.hostname)) return;
  const KEY = "__CALCIFER_KEY__";
  const enc = encodeURIComponent;
  const json = JSON.stringify;
  const attach = Element.prototype.attachShadow;
  const on = EventTarget.prototype.addEventListener;
  const listen = (t, ev, f, opt) => on.call(t, ev, f, opt);

  // 도구줄 요청(calcifer-…://)은 Navigation API 의 navigate 이벤트로 페이지에 주소(열쇠 포함)가 보인다(보안 검사).
  // 문서 시작에 가장 먼저 손잡이를 걸어, 그 이동이면 뒤에 걸린 페이지 손잡이(onnavigate 포함)가 받지 못하게 한다
  if (window.navigation) {
    const stop = Event.prototype.stopImmediatePropagation;
    listen(window.navigation, "navigate", (e) => {
      if (/^calcifer-/.test(String(e.destination?.url))) stop.call(e);
    });
  }

  // 열쇠가 든 메시지는 객체를 거치지 않고 글자로 직접 잇는다. JSON.stringify 에 객체를 넘기면 페이지가 심은
  // Object.prototype.toJSON 이 그 객체(열쇠 포함)를 받는다(보안 검사). 문자열은 toJSON 을 부르지 않는다
  const field = (k, v) => json(k) + ":" + json(typeof v === "string" ? v : "");
  const send = (kind, pairs) => {
    let body = field("k", KEY);
    for (const [k, v] of pairs) body = body + "," + field(k, v);
    location.href = "calcifer-" + kind + "://x?d=" + enc("{" + body + "}");
  };

  const css = `
    :host { all: initial; }
    * { box-sizing: border-box; font: 13px/1.45 -apple-system, BlinkMacSystemFont, "Apple SD Gothic Neo", "Pretendard", sans-serif; }
    .panel { background: #ffffff; color: #1f1f1f; border: 1px solid #d6d3cf; border-radius: 10px;
      box-shadow: 0 6px 24px rgba(0,0,0,.18); padding: 8px; display: flex; flex-direction: column; gap: 8px; max-width: 340px; }
    .row { display: flex; gap: 6px; flex-wrap: wrap; }
    button { cursor: pointer; border: 1px solid #d6d3cf; background: #f6f5f3; color: #1f1f1f; border-radius: 7px; padding: 6px 10px; }
    button:hover { background: #ecebe8; }
    button:focus-visible, input:focus-visible { outline: 2px solid #c2552b; outline-offset: 1px; }
    button.main { background: #c2552b; border-color: #c2552b; color: #ffffff; }
    button.main:hover { background: #a84823; }
    p { margin: 0; word-break: keep-all; overflow-wrap: anywhere; }
    .hint { color: #5c5a57; }
    label { display: flex; flex-direction: column; gap: 4px; }
    input { border: 1px solid #d6d3cf; border-radius: 7px; padding: 6px 8px; color: #1f1f1f; background: #ffffff; }
    [hidden] { display: none !important; }
    @media (prefers-color-scheme: dark) {
      .panel { background: #2a2927; color: #f1efec; border-color: #4a4845; }
      button, input { background: #3a3936; color: #f1efec; border-color: #4a4845; }
      button:hover { background: #46443f; }
      .hint { color: #b9b5af; }
    }`;

  // 도구줄 상태. 문서가 읽힌 뒤 start() 가 채운다
  let host = null;
  let box = null;
  let ui = null;
  let picking = false;
  let chosen = null;

  const ours = (e) => !!host && e.composedPath().some((n) => n === host || n === box);
  const mark = (el) => {
    if (!box) return;
    if (!el) return void (box.style.display = "none");
    const r = el.getBoundingClientRect();
    Object.assign(box.style, { display: "block", left: `${r.left}px`, top: `${r.top}px`, width: `${r.width}px`, height: `${r.height}px` });
  };
  const textOf = (el) =>
    (el.innerText || el.getAttribute("alt") || el.getAttribute("aria-label") || el.getAttribute("placeholder") || el.value || "")
      .replace(/\s+/g, " ").trim().slice(0, 120);
  const selector = (el) => {
    const parts = [];
    for (let n = el; n && n.nodeType === 1 && n !== document.documentElement && parts.length < 5; n = n.parentElement) {
      let s = n.localName;
      if (n.id && /^[A-Za-z][\w-]*$/.test(n.id)) {
        parts.unshift(`${s}#${n.id}`);
        break;
      }
      const cls = [...n.classList].filter((c) => /^[A-Za-z][\w-]*$/.test(c)).slice(0, 2);
      if (cls.length) s += `.${cls.join(".")}`;
      const p = n.parentElement;
      if (p) {
        const same = [...p.children].filter((c) => c.localName === n.localName);
        if (same.length > 1) s += `:nth-of-type(${same.indexOf(n) + 1})`;
      }
      parts.unshift(s);
    }
    return parts.join(" > ");
  };

  // ---------- 문서 시작에 거는 손잡이 ----------

  // 도구줄에서 난 이벤트는 페이지 손잡이에 닿지 않게 여기서 멈춘다(기본 동작은 그대로라 글자 입력·제출은 된다)
  const fence = (e) => {
    if (!ours(e)) return false;
    e.stopImmediatePropagation();
    return true;
  };
  // 고르는 동안 페이지의 누르기 동작을 막는다
  const hold = (e) => {
    if (fence(e) || !picking || !e.isTrusted) return;
    e.preventDefault();
    e.stopImmediatePropagation();
  };
  for (const ev of ["pointerdown", "mousedown", "mouseup", "pointerup", "touchstart", "touchend", "dblclick", "contextmenu"])
    listen(window, ev, hold, true);
  for (const ev of ["keydown", "keyup", "keypress", "beforeinput", "input", "focusin", "focusout", "wheel"])
    listen(window, ev, (e) => {
      if (ev === "keydown" && e.key === "Escape" && (picking || chosen)) ui?.reset();
      fence(e);
    }, true);
  listen(window, "mouseover", (e) => {
    if (fence(e)) return;
    if (picking) mark(e.target);
  }, true);
  listen(window, "click", (e) => {
    if (ours(e)) {
      // 페이지가 만든 가짜 클릭으로 도구줄 동작을 일으키지 못하게 사람 입력만 받는다(보안 검사)
      if (e.isTrusted) ui?.press(e);
      e.stopImmediatePropagation();
      return;
    }
    if (picking && e.isTrusted) {
      e.preventDefault();
      e.stopImmediatePropagation();
      ui?.choose(e.target);
      return;
    }
    // 바깥 사이트 링크는 이 창에서 열지 않는다(내용이 밖으로 나가는 길을 막음)
    if (e.button !== 0) return;
    const a = e.target.closest?.("a[href]");
    if (!a) return;
    const u = new URL(a.href, location.href);
    if (/^https?:$/.test(u.protocol) && u.origin !== location.origin) {
      e.preventDefault();
      ui?.say("바깥 사이트 링크는 미리보기에서 열지 않아요.", 4000);
    }
  }, true);
  // 고른 곳 표시를 스크롤·창 크기에 따라 다시 맞춘다
  const remark = () => chosen && mark(chosen);
  listen(window, "scroll", remark, { capture: true, passive: true });
  listen(window, "resize", remark, { passive: true });

  // ---------- 도구줄 그리기 ----------

  function start() {
    host = document.createElement("calcifer-preview-tools");
    host.style.cssText = "all:initial;position:fixed;right:16px;bottom:16px;z-index:2147483647";
    const root = attach.call(host, { mode: "closed" });
    root.innerHTML = `<style>${css}</style>
      <div class="panel" role="toolbar" aria-label="Calcifer 미리보기 도구">
        <p class="hint" data-r="tip" hidden></p>
        <div class="row" data-r="bar">
          <button type="button" class="main" data-a="pick">고칠 곳 고르기</button>
          <button type="button" data-a="reload">새로 고침</button>
          <button type="button" data-a="open">브라우저로 열기</button>
          <button type="button" data-a="move" aria-label="도구줄을 왼쪽으로 옮기기">◀ 옮기기</button>
        </div>
        <form data-r="ask" hidden>
          <p data-r="what"></p>
          <label>어떻게 바꿀까요?<input name="want" maxlength="300" placeholder="예: 글자를 더 크게 (비워도 돼요)" autocomplete="off"></label>
          <div class="row" style="margin-top:8px">
            <button type="submit" class="main">입력칸에 넣기</button>
            <button type="button" data-a="cancel">취소</button>
          </div>
        </form>
      </div>`;
    box = document.createElement("calcifer-preview-mark");
    box.style.cssText =
      "all:initial;position:fixed;pointer-events:none;z-index:2147483646;border:2px solid #c2552b;background:rgba(194,85,43,.12);border-radius:3px;display:none";
    document.documentElement.append(box, host);

    const $ = (r) => root.querySelector(`[data-r="${r}"]`);
    const tip = $("tip"), bar = $("bar"), ask = $("ask"), what = $("what");
    const pickBtn = root.querySelector('[data-a="pick"]');
    const input = ask.querySelector("input");
    let tipTimer = 0;

    const say = (t, ms = 0) => {
      tip.textContent = t;
      tip.hidden = !t;
      clearTimeout(tipTimer);
      if (ms) tipTimer = setTimeout(() => (tip.hidden = true), ms);
    };
    const setPicking = (v) => {
      picking = v;
      pickBtn.textContent = v ? "그만 고르기" : "고칠 곳 고르기";
      document.documentElement.style.cursor = v ? "crosshair" : "";
      say(v ? "고칠 곳을 눌러 주세요. Esc 를 누르면 그만둬요." : "");
      if (!v && !chosen) mark(null);
    };
    const reset = () => {
      chosen = null;
      ask.hidden = true;
      bar.hidden = false;
      setPicking(false);
      mark(null);
    };
    const choose = (el) => {
      chosen = el;
      setPicking(false);
      mark(el);
      const t = textOf(el);
      what.textContent = t ? `고른 부분: "${t.slice(0, 60)}"` : "고른 부분을 표시했어요.";
      ask.hidden = false;
      bar.hidden = true;
      input.value = "";
      input.focus();
    };
    // 닫힌 도구줄 안쪽은 창 단계에서 보이지 않아, 누른 자리(키보드면 초점)로 단추를 찾는다
    const press = (e) => {
      const el = e.detail === 0 ? root.activeElement : root.elementFromPoint(e.clientX, e.clientY);
      const btn = el?.closest?.("[data-a]");
      const a = btn?.dataset.a;
      if (a === "pick") setPicking(!picking);
      else if (a === "reload") location.reload();
      else if (a === "open") send("open", []);
      else if (a === "cancel") reset();
      else if (a === "move") {
        // 페이지 오른쪽 아래 단추(문의·위로 가기 등)를 가리지 않게 좌우로 옮긴다(사용자 리뷰)
        const left = host.style.left === "";
        host.style.left = left ? "16px" : "";
        host.style.right = left ? "" : "16px";
        btn.textContent = left ? "옮기기 ▶" : "◀ 옮기기";
        btn.setAttribute("aria-label", left ? "도구줄을 오른쪽으로 옮기기" : "도구줄을 왼쪽으로 옮기기");
      }
    };
    listen(ask, "submit", (e) => {
      e.preventDefault();
      if (!e.isTrusted) return;
      if (!chosen) return reset();
      send("pick", [["page", location.pathname], ["tag", chosen.localName], ["sel", selector(chosen)], ["text", textOf(chosen)], ["want", input.value]]);
      reset();
      say("Calcifer 입력칸에 넣었어요. 확인하고 보내 주세요.", 4000);
    });
    ui = { say, reset, choose, press };
  }

  if (document.readyState === "loading") listen(document, "DOMContentLoaded", start, { once: true });
  else start();
})();
