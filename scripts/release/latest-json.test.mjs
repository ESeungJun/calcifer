// node --test scripts/release/  (이슈 251)
import { test } from "node:test";
import assert from "node:assert/strict";
import { manifest } from "./latest-json.mjs";

test("플랫폼마다 주소와 서명을 적는다", () => {
  const m = manifest("2.1.0", { "Calcifer-mac-apple-silicon.app.tar.gz": "c2ln\n", "Calcifer-windows-update.exe": "d2lu", "SHA256SUMS": "x" }, new Date(0));
  assert.equal(m.version, "2.1.0");
  assert.equal(m.pub_date, "1970-01-01T00:00:00.000Z");
  assert.deepEqual(Object.keys(m.platforms).sort(), ["darwin-aarch64", "windows-x86_64"]);
  assert.equal(m.platforms["darwin-aarch64"].signature, "c2ln");
  assert.equal(m.platforms["windows-x86_64"].url, "https://github.com/ESeungJun/calcifer/releases/download/v2.1.0/Calcifer-windows-update.exe");
});

test("서명이 없거나 버전이 이상하면 만들지 않는다", () => {
  assert.throws(() => manifest("2.1.0", {}));
  assert.throws(() => manifest("2.1.0", { "Calcifer-mac-intel.app.tar.gz": "  " }));
  assert.throws(() => manifest("v2.1", { "Calcifer-mac-intel.app.tar.gz": "c2ln" }));
});
