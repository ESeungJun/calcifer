import { afterEach, describe, expect, it, test } from "vitest";
import { dictFor, isLang, setLang, systemLang, t, tk } from "./index.svelte";
import { parts } from "./en";

describe("화면 언어(이슈 246)", () => {
  afterEach(() => setLang("ko"));

  it("한국어면 문장 그대로, 값 자리는 채운다", () => {
    expect(t("언어")).toBe("언어");
    expect(t("파일 {n}개", { n: 3 })).toBe("파일 3개");
  });

  it("영어면 사전에서 바꾸고, 사전에 없으면 한국어 그대로", () => {
    setLang("en");
    expect(t("언어")).toBe("Language");
    expect(t("사전에 없는 문장")).toBe("사전에 없는 문장");
    expect(document.documentElement.lang).toBe("en");
  });

  it("하나·여럿을 vars.n 으로 고른다", () => {
    const d = dictFor("en");
    d["시험 {n}개"] = ["{n} test", "{n} tests"];
    setLang("en");
    expect(t("시험 {n}개", { n: 1 })).toBe("1 test");
    expect(t("시험 {n}개", { n: 2 })).toBe("2 tests");
    delete d["시험 {n}개"];
  });

  it("tk 는 표시만 하고 바꾸지 않는다", () => {
    setLang("en");
    expect(tk("언어")).toBe("언어");
  });

  it("언어 값 검사와 컴퓨터 언어", () => {
    expect(isLang("en")).toBe(true);
    expect(isLang("fr")).toBe(false);
    expect(systemLang()).toBe("ko"); // test-setup 이 ko-KR 로 둔다
  });

  it("같은 문장은 영역이 달라도 번역이 하나다", () => {
    const seen = new Map<string, string>();
    for (const [area, dict] of Object.entries(parts)) {
      for (const [k, v] of Object.entries(dict)) {
        const before = seen.get(k);
        if (before !== undefined) expect(JSON.stringify(v), `${area}: ${k}`).toBe(before);
        seen.set(k, JSON.stringify(v));
      }
    }
  });

  it("번역문은 한국어 문장의 {이름} 자리를 그대로 가진다", () => {
    const names = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");
    for (const [k, v] of Object.entries(dictFor("en"))) {
      for (const e of typeof v === "string" ? [v] : v) {
        // 하나일 때 문장은 {n} 을 빼도 된다("1 file" 대신 "a file")
        const want = typeof v === "string" ? names(k) : names(k).replace(/(^|,)n(,|$)/, "$1").replace(/^,|,$/g, "");
        const got = typeof v === "string" ? names(e) : names(e).replace(/(^|,)n(,|$)/, "$1").replace(/^,|,$/g, "");
        expect(got, k).toBe(want);
      }
    }
  });
});

test("사전에 없는 상속 이름(constructor·toString)도 한국어 그대로 두고 깨지지 않는다", () => {
  setLang("en");
  expect(t("constructor")).toBe("constructor");
  expect(t("toString", { n: 2 })).toBe("toString");
  expect(t("{constructor}", {})).toBe("{constructor}");
  setLang("ko");
});
