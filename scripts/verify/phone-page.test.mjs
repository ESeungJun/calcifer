// 휴대폰 화면(이슈 399)의 서명·다시 보내기 코드를 page.html 에서 그대로 꺼내 시험한다. 돌리기: node --test scripts/verify/phone-page.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import crypto from "node:crypto";
import { readFileSync } from "node:fs";

const html = readFileSync(new URL("../../crates/calcifer-core/src/approve/page.html", import.meta.url), "utf8");
const from = html.indexOf("const K=[]");
const to = html.indexOf("/* 주소의 # 뒤: 묶기 코드");
assert.ok(from > 0 && to > from, "page.html 에서 서명 코드를 찾지 못했어요");

const A = "a".repeat(32);
const B = "b".repeat(32);
/** fetch 와 저장소만 가짜로 바꾼 화면 코드 */
function page(fetch) {
  const dropped = [];
  let saved = "비밀";
  const make = new Function(
    "fetch",
    "ls",
    `"use strict";let RUN="${A}",key="비밀";${html.slice(from, to)}return {sha256,mac,call,get key(){return key},get run(){return RUN}}`,
  );
  return Object.assign(make(fetch, { get: () => saved, drop: () => ((saved = null), dropped.push(1)) }), { dropped });
}
const hmac = (k, m) => crypto.createHmac("sha256", k).update(m).digest("hex");
const reply = (status, body) => ({ status, ok: status === 200, text: async () => JSON.stringify(body) });

test("직접 쓴 SHA-256·HMAC 이 표준과 같다", () => {
  const p = page();
  for (let n = 0; n <= 200; n++) {
    const m = crypto.randomBytes(n);
    assert.equal(Buffer.from(p.sha256(m)).toString("hex"), crypto.createHash("sha256").update(m).digest("hex"), `${n}바이트`);
    const text = m.toString("base64") + "한글🙂";
    assert.equal(p.mac(A, text), hmac(A, text));
  }
});

/** 진짜 서버처럼: 지금 run 으로 서명한 처음 보는 번호만 받는다 */
function server(run, used = new Set()) {
  return async (path, { method = "GET", headers, body = "" }) => {
    await new Promise((ok) => setTimeout(ok, 1));
    const [n, sig] = headers["X-Calcifer"].split(".");
    if (sig !== hmac("비밀", `${run}\n${n}\n${method}\n${path}\n${body}`)) return reply(401, { run });
    if (used.has(n)) return reply(409, { last: Math.max(...[...used].map(Number)) });
    used.add(n);
    return reply(200, { path });
  };
}

test("컴퓨터에서 껐다 켠 뒤 요청이 겹쳐도 묶음이 풀리지 않는다", async () => {
  const p = page(server(B));
  const got = await Promise.all([p.call("/chats"), p.call("/chat?id=1"), p.call("/answer", { yes: true })]);
  assert.deepEqual(got.map((r) => r.status), [200, 200, 200]);
  assert.equal(p.dropped.length, 0);
  assert.equal(p.run, B);
});

test("이미 쓴 번호라고 하면 더 큰 번호로 다시 보낸다", async () => {
  const real = Date.now;
  const ahead = real() + 1e6;
  const q = page(server(A, new Set([String(ahead)])));
  Date.now = () => ahead;
  try {
    assert.equal((await q.call("/chats")).status, 200);
  } finally {
    Date.now = real;
  }
});

test("컴퓨터에서 끊은 휴대폰은 비밀값을 지운다", async () => {
  const p = page(async () => reply(401, { run: A }));
  await assert.rejects(p.call("/chats"));
  assert.equal(p.key, null);
  assert.equal(p.dropped.length, 1);
});

test("형식이 다른 run 에는 서명하지 않는다", async () => {
  let sent = 0;
  const p = page(async () => (sent++, reply(401, { run: `${A}\n1\nPOST\n/answer` })));
  await assert.rejects(p.call("/chats"));
  assert.equal(sent, 1);
  assert.equal(p.run, A);
});
