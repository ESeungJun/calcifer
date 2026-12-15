// 미리보기 창에 넣는 도구줄(이슈 141). 이 컴퓨터 안 주소(127.0.0.1·localhost)의 맨 위 문서에서만 돈다.
// 앱 명령은 부르지 않는다(이 창에는 권한이 없음). 고른 곳은 moru-pick:// 로 이동을 시도해 알리고,
// Rust 의 on_navigation 이 그 이동을 막고 내용을 메인 창 입력칸으로 넘긴다.
(() => {
  if (window.top !== window || window.__moruPreview) return;
  if (!/^(127\.0\.0\.1|localhost|\[::1\])$/.test(location.hostname)) return;
  window.__moruPreview = true;

  const send = (kind, data) => {
    location.href = `moru-${kind}://x?d=${encodeURIComponent(JSON.stringify(data))}`;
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

  function start() {
    const host = document.createElement("moru-preview-tools");
    host.style.cssText = "all:initial;position:fixed;right:16px;bottom:16px;z-index:2147483647";
    const root = host.attachShadow({ mode: "closed" });
    root.innerHTML = `<style>${css}</style>
      <div class="panel" role="toolbar" aria-label="Moru 미리보기 도구">
        <p class="hint" data-r="tip" hidden></p>
        <div class="row" data-r="bar">
          <button type="button" class="main" data-a="pick">고칠 곳 고르기</button>
          <button type="button" data-a="reload">새로 고침</button>
          <button type="button" data-a="open">브라우저로 열기</button>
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
    const box = document.createElement("moru-preview-mark");
    box.style.cssText =
      "all:initial;position:fixed;pointer-events:none;z-index:2147483646;border:2px solid #c2552b;background:rgba(194,85,43,.12);border-radius:3px;display:none";
    document.documentElement.append(box, host);

    const $ = (r) => root.querySelector(`[data-r="${r}"]`);
    const tip = $("tip"), bar = $("bar"), ask = $("ask"), what = $("what");
    const input = ask.querySelector("input");
    let picking = false;
    let chosen = null;
    let tipTimer = 0;

    const say = (t, ms = 0) => {
      tip.textContent = t;
      tip.hidden = !t;
      clearTimeout(tipTimer);
      if (ms) tipTimer = setTimeout(() => (tip.hidden = true), ms);
    };
    const ours = (el) => el === host || el === box;
    const mark = (el) => {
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

    const stop = (e) => {
      if (!picking || ours(e.target)) return;
      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();
    };
    const hover = (e) => {
      if (picking && !ours(e.target)) mark(e.target);
    };
    const choose = (e) => {
      if (!picking || ours(e.target)) return;
      stop(e);
      chosen = e.target;
      setPicking(false);
      mark(chosen);
      const t = textOf(chosen);
      what.textContent = t ? `고른 부분: <${chosen.localName}> "${t.slice(0, 60)}"` : `고른 부분: <${chosen.localName}>`;
      ask.hidden = false;
      bar.hidden = true;
      input.value = "";
      input.focus();
    };
    function setPicking(on) {
      picking = on;
      document.documentElement.style.cursor = on ? "crosshair" : "";
      if (on) say("고칠 곳을 눌러 주세요. Esc 를 누르면 그만둬요.");
      else say("");
      if (!on && !chosen) mark(null);
    }
    const reset = () => {
      chosen = null;
      ask.hidden = true;
      bar.hidden = false;
      setPicking(false);
      mark(null);
    };

    for (const ev of ["pointerdown", "mousedown", "mouseup", "pointerup", "touchstart"]) addEventListener(ev, stop, true);
    addEventListener("mouseover", hover, true);
    addEventListener("click", choose, true);
    // 바깥 사이트 링크는 이 창에서 옮겨 가지 않고 기본 브라우저로 연다
    addEventListener("click", (e) => {
      if (picking || e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey) return;
      const a = e.target.closest?.("a[href]");
      if (!a || a.hasAttribute("download")) return;
      const u = new URL(a.href, location.href);
      if (!/^https?:$/.test(u.protocol) || u.origin === location.origin) return;
      e.preventDefault();
      send("open", { url: u.href });
    });
    addEventListener("keydown", (e) => {
      if (e.key === "Escape" && (picking || chosen)) reset();
    }, true);

    root.addEventListener("click", (e) => {
      const a = e.target.closest?.("[data-a]")?.dataset.a;
      if (a === "pick") setPicking(!picking);
      else if (a === "reload") location.reload();
      else if (a === "open") send("open", { url: location.href });
      else if (a === "cancel") reset();
    });
    ask.addEventListener("submit", (e) => {
      e.preventDefault();
      if (!chosen) return reset();
      send("pick", { page: location.pathname, tag: chosen.localName, sel: selector(chosen), text: textOf(chosen), want: input.value });
      reset();
      say("Moru 입력칸에 넣었어요. 확인하고 보내 주세요.", 4000);
    });
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start, { once: true });
  else start();
})();
