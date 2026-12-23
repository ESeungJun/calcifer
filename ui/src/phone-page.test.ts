// 휴대폰 화면(이슈 399·475)을 그대로 띄우고 서버만 가짜로 바꿔, 요청이 겹치는 순서를 시험한다
import { createHmac } from "node:crypto";
import { readFileSync } from "node:fs";
// @ts-expect-error 형식 선언이 없는 시험 도구
import { JSDOM } from "jsdom";
import { afterEach, expect, test } from "vitest";

const RUN = "a".repeat(32);
const OLD = "1".repeat(64);
const CODE = "2".repeat(32);
// 글은 이름 그대로 보이게 한다(T.stale → "stale")
const html = readFileSync("crates/calcifer-core/src/approve/page.html", "utf8")
  .replaceAll("@@nonce@@", "n")
  .replace("@@run@@", RUN)
  .replace("@@tokens@@", "")
  .replace("@@texts@@", "new Proxy({max:50},{get:(o,k)=>k in o?o[k]:k})");
const hmac = (k: string, m: string) => createHmac("sha256", k).update(m).digest("hex");
const wait = (ms: number) => new Promise((ok) => setTimeout(ok, ms));

type Answer = { id: string; seq: number; yes: boolean; ok: boolean };
/** 진짜 서버와 같은 서명 규칙. 묶기는 코드와 난수로 비밀값을 만든다 */
function computer() {
  const pc = {
    devices: new Set([OLD]),
    code: null as string | null,
    seq: { A: 1, B: 100 } as Record<string, number>,
    answers: [] as Answer[],
    down: false,
    /** 답을 붙잡아 두는 곳. 풀 때 false 면 끊긴 것 */
    hold: null as Promise<boolean> | null,
    async fetch(path: string, { method = "GET", headers = {}, body = "" }: { method?: string; headers?: Record<string, string>; body?: string }) {
      await wait(1);
      if (pc.down) throw new TypeError("끊김");
      const out = (status: number, v: unknown) => ({ status, ok: status === 200, text: async () => (typeof v === "string" ? v : JSON.stringify(v)) });
      const [n, sig] = (headers["X-Calcifer"] ?? ".").split(".");
      const by = (k: string) => sig === hmac(k, `${RUN}\n${n}\n${method}\n${path}\n${body}`);
      if (path === "/pair") {
        if (!pc.code || !by(pc.code)) return out(403, "지난 코드");
        pc.devices.add(hmac(pc.code, `device\n${JSON.parse(body).salt}`));
        pc.code = null;
        return out(200, { ok: true });
      }
      const who = [...pc.devices].find(by);
      if (!who) return out(401, { run: RUN });
      const chat = (id: string) => ({ id, title: `대화 ${id}`, folder: "", status: "waiting", stage: null, step: 0, steps: 0, updated: 0 });
      if (path === "/leave") return pc.devices.delete(who), out(200, { ok: true });
      if (path === "/chats") return out(200, [chat("A"), chat("B")]);
      if (path === "/answer") {
        const a = JSON.parse(body);
        if (pc.hold && !(await pc.hold)) throw new TypeError("끊김");
        const ok = pc.seq[a.id] === a.seq;
        pc.answers.push({ ...a, ok });
        if (ok) pc.seq[a.id] += 1000;
        return out(200, { ok });
      }
      const id = path.slice("/chat?id=".length);
      const seq = pc.seq[id];
      return out(200, { chat: chat(id), lines: [{ kind: "plan", text: "", html: `<p>계획 ${seq}</p>`, files: [] }], more: false, ask: { id, seq, deletes: [], runs: [], outs: [], note: "" } });
    },
  };
  return pc;
}

const opened: JSDOM[] = [];
afterEach(() => opened.splice(0).forEach((d) => d.window.close()));
/** 탭 하나. `store` 를 같이 넘기면 같은 휴대폰의 다른 탭이다 */
function phone(pc: ReturnType<typeof computer>, store = new Map([["calcifer-key", OLD]]), hash = "") {
  let tick = () => {};
  const errors: string[] = [];
  const dom = new JSDOM(html, {
    url: `http://192.168.0.2:5000/${hash}`,
    runScripts: "dangerously",
    beforeParse(w: any) {
      w.fetch = pc.fetch;
      w.TextEncoder = TextEncoder;
      w.Uint8Array = Uint8Array;
      w.scrollTo = () => {};
      w.Element.prototype.scrollIntoView = () => {};
      w.setInterval = (f: () => void) => ((tick = f), 0);
      Object.defineProperty(w.document, "hidden", { value: false });
      Object.defineProperty(w, "localStorage", { value: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => store.set(k, v), removeItem: (k: string) => store.delete(k) } });
      w.addEventListener("unhandledrejection", (e: any) => errors.push(String(e.reason)));
    },
  });
  opened.push(dom);
  const doc: Document = dom.window.document;
  const main = () => [...doc.querySelectorAll("main")].find((m) => !m.hidden)!;
  return {
    store,
    errors,
    /** 3초마다 살피는 것 한 번 */
    look: async () => (tick(), await wait(30)),
    go: async (to: string) => ((dom.window.location.hash = to), await wait(40)),
    screen: () => main().id,
    text: () => main().textContent!,
    decide: () => doc.querySelector("#decide .in")!.textContent!,
    buttons: () => [...doc.querySelectorAll<HTMLButtonElement>("#decide .btn")],
  };
}
const ready = () => wait(850);

test("옛 계획을 두 번 눌러도 읽지 않은 새 계획은 시작되지 않는다", async () => {
  const pc = computer();
  const p = phone(pc, undefined, "#c=A");
  await ready();
  pc.seq.A = 2; // 컴퓨터에서 계획이 바뀜
  p.buttons()[0].click();
  await wait(60);
  expect(p.text()).toContain("계획 2");
  expect(p.decide()).toContain("stale");
  p.buttons()[0].click();
  await wait(60);
  expect(pc.answers).toEqual([{ id: "A", seq: 1, yes: true, ok: false }]);
  await ready();
  p.buttons()[0].click();
  await wait(60);
  expect(pc.answers.at(-1)).toMatchObject({ seq: 2, ok: true });
});

test("답을 보내는 동안에는 다른 버튼이 다시 켜지지 않는다", async () => {
  const pc = computer();
  const p = phone(pc, undefined, "#c=A");
  await wait(40);
  pc.hold = wait(1200).then(() => true);
  p.buttons()[1].click(); // 잠긴 0.8초 안에 '그대로 두기'
  await ready();
  expect(p.buttons().map((b) => b.disabled)).toEqual([true, true]);
  await wait(500);
  expect(pc.answers).toHaveLength(1);
  expect(p.decide()).toBe("kept");
});

test("보내는 사이 다른 대화로 옮기면 결과는 그 대화에만 보인다", async () => {
  for (const reached of [true, false]) {
    const pc = computer();
    const p = phone(pc, undefined, "#c=A");
    await ready();
    let done = (_: boolean) => {};
    pc.hold = new Promise((ok) => (done = ok));
    if (reached) pc.seq.A = 2;
    p.buttons()[0].click();
    await p.go("");
    await p.go("#c=B");
    expect(p.text()).toContain("계획 100"); // 앞 답을 기다리느라 멈추지 않는다
    done(reached);
    await wait(60);
    await p.look();
    expect(p.decide()).not.toMatch(/stale|notSent/);
    await p.go("#c=A");
    expect(p.decide()).toContain(reached ? "stale" : "notSent");
    expect(p.errors).toEqual([]);
  }
});

test("보내지 못하면 버튼과 까닭이 그 자리에 남는다", async () => {
  const pc = computer();
  const p = phone(pc, undefined, "#c=A");
  await ready();
  pc.down = true;
  p.buttons()[0].click();
  await wait(40);
  expect(p.decide()).toContain("notSent");
  expect(p.buttons().map((b) => b.disabled)).toEqual([false, false]);
});

test("다른 탭에서 다시 묶어도 옛 탭이 새 묶음을 지우지 않는다", async () => {
  const pc = computer();
  const old = phone(pc);
  await wait(40);
  pc.code = CODE;
  const fresh = phone(pc, old.store, `#${CODE}`);
  await wait(80);
  expect(fresh.screen()).toBe("chats");
  expect(pc.devices.size).toBe(1);
  await old.look();
  expect(old.screen()).toBe("chats");
  expect(pc.devices).toContain(old.store.get("calcifer-key"));
  expect(old.store.get("calcifer-key")).not.toBe(CODE); // QR 값을 그대로 쓰지 않는다
});

test("목록이 열린 탭에서 다시 묶어도 묶기 화면에 갇히지 않는다", async () => {
  // 성공
  let pc = computer();
  let p = phone(pc);
  await wait(40);
  pc.code = CODE;
  await p.go(`#${CODE}`);
  await wait(60);
  expect(p.screen()).toBe("chats");
  expect(p.text()).toContain("tip");
  // 지난 코드: 앞서 묶은 것으로 돌아가고 까닭을 알린다
  pc = computer();
  p = phone(pc);
  await wait(40);
  await p.go(`#${CODE}`);
  await wait(60);
  expect(p.screen()).toBe("chats");
  expect(p.text()).toContain("지난 코드");
  // 컴퓨터가 잠깐 꺼졌다 돌아옴
  pc.down = true;
  await p.go(`#${CODE}`);
  await wait(60);
  expect(p.text()).toContain("noPc");
  pc.down = false;
  await p.look();
  expect(p.screen()).toBe("chats");
});

test("처음 묶다 실패하면 저장한 것을 남기지 않는다", async () => {
  const p = phone(computer(), new Map(), `#${CODE}`);
  await wait(80);
  expect(p.text()).toContain("지난 코드");
  expect(p.store.size).toBe(0);
});
