import { describe, expect, it } from "vitest";
import { fileKind, KIND_ICON } from "./filekind";
import { PATHS } from "./Icon.svelte";

describe("fileKind", () => {
  it("확장자로 종류를 고른다(대소문자·한글 이름 상관없음)", () => {
    expect(fileKind("매장 사진.PNG")).toBe("image");
    expect(fileKind("앱아이콘.icns")).toBe("image");
    expect(fileKind("main.rs")).toBe("code");
    expect(fileKind("index.html")).toBe("web");
    expect(fileKind("package.json")).toBe("data");
    expect(fileKind("가격표.xlsx")).toBe("sheet");
    expect(fileKind("작년 안내문.hwp")).toBe("doc");
    expect(fileKind("계약서.pdf")).toBe("pdf");
    expect(fileKind("예전 자료.tar.gz")).toBe("archive");
    expect(fileKind(".env")).toBe("data");
  });

  it("확장자 없는 흔한 이름과 모르는 것", () => {
    expect(fileKind("LICENSE")).toBe("doc");
    expect(fileKind("README.md")).toBe("doc");
    expect(fileKind("Makefile")).toBe("code");
    expect(fileKind("이상한.qqq")).toBe("file");
    expect(fileKind("이름만")).toBe("file");
  });

  it("종류마다 아이콘이 모음에 있다", () => {
    for (const icon of Object.values(KIND_ICON)) expect(PATHS[icon]).toBeTruthy();
  });
});
