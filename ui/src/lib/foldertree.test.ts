import { describe, expect, it } from "vitest";
import type { Row } from "../app";
import { folderTree, isWide, norm, tildePath } from "./foldertree";

let n = 0;
/** 대화 줄. 폴더 이름은 경로 끝 이름 */
const row = (folder: string, extra: Partial<Row> = {}): Row =>
  ({ id: `r${n++}`, folder, folder_name: folder.replaceAll("\\", "/").split("/").pop(), title: "대화", status: "idle", meta: "", updated: 0, live: null, ...extra }) as Row;
/** 묶음 모양을 글로: 이름[머리 대화 수](하위 이름 …) */
const shape = (rows: Row[], shown?: Row[]) =>
  folderTree(rows, shown).map((g) => `${g.name}${g.head ? `[${g.head.nodes.length}]` : ""}${g.subs.length ? `(${g.subs.map((s) => s.name).join(", ")})` : ""}`);

describe("folderTree", () => {
  it("조상 폴더 아래로 묶음", () => {
    const rows = [row("/Users/me/Desktop/가게/홈페이지"), row("/Users/me/Desktop/가게"), row("/Users/me/Desktop/가게/메뉴판")];
    expect(shape(rows)).toEqual(["가게[1](홈페이지, 메뉴판)"]);
  });

  it("형제 폴더 둘이면 부모로 묶음(부모에서 대화한 적 없어도)", () => {
    const rows = [row("/Users/me/Projects/웹/블로그"), row("/Users/me/Projects/웹/쇼핑몰")];
    const [g] = folderTree(rows);
    expect(shape(rows)).toEqual(["웹(블로그, 쇼핑몰)"]);
    expect(g.head).toBeNull();
    expect(g.key).toBe("/Users/me/Projects/웹");
  });

  it("형제가 하나뿐이면 묶지 않음", () => {
    expect(shape([row("/Users/me/Projects/웹/블로그"), row("/Users/me/Projects/앱")])).toEqual(["블로그[1]", "앱[1]"]);
  });

  it("넓은 폴더는 묶음 머리가 아님", () => {
    // 바탕화면 바로 아래 둘, 새 폴더 기본 자리(문서/Calcifer) 아래 둘, 홈에서 연 대화
    const rows = [row("/Users/me/Desktop/a"), row("/Users/me/Desktop/b"), row("/Users/me/Documents/Calcifer/메뉴"), row("/Users/me/Documents/Calcifer/빈 폴더"), row("/Users/me")];
    expect(shape(rows)).toEqual(["a[1]", "b[1]", "메뉴[1]", "빈 폴더[1]", "me[1]"]);
    expect(["/", "/Users/me", "/Users/me/Downloads", "c:/users/me/onedrive", "/Volumes/외장"].every(isWide)).toBe(true);
    expect(isWide("/Users/me/Desktop/가게")).toBe(false);
  });

  it("클라우드 폴더(OneDrive 바탕화면·iCloud·구글 드라이브·Dropbox)도 넓은 폴더", () => {
    const wide = [
      "C:/Users/me/OneDrive/Desktop", "c:/users/me/onedrive - 회사/바탕 화면", "/Users/me/Library/Mobile Documents/com~apple~CloudDocs",
      "/Users/me/Library/CloudStorage/GoogleDrive-me@example.com/My Drive", "/Users/me/Library/CloudStorage/GoogleDrive-me@example.com/내 드라이브",
      "/Users/me/Dropbox", "/Users/me/Pictures", "/Users/me/Documents/Calcifer",
    ];
    expect(wide.filter((p) => !isWide(norm(p)))).toEqual([]);
    expect(isWide(norm("C:/Users/me/OneDrive/Desktop/가게"))).toBe(false);
    const rows = [row("C:\\Users\\me\\OneDrive\\Desktop\\a"), row("C:\\Users\\me\\OneDrive\\Desktop\\b")];
    expect(shape(rows)).toEqual(["a[1]", "b[1]"]);
  });

  it("혼자 있던 폴더에 형제가 생기면 부모 묶음이 그 폴더 자리를 이어받음", () => {
    const blog = row("/Users/me/Projects/웹/블로그");
    const rows = [row("/Users/me/Desktop/가게"), blog];
    expect(shape(rows)).toEqual(["가게[1]", "블로그[1]"]);
    expect(shape([row("/Users/me/Projects/웹/쇼핑몰"), ...rows])).toEqual(["가게[1]", "웹(쇼핑몰, 블로그)"]);
  });

  it("검색으로 하위 폴더가 다 걸러져도 묶음 머리 모양은 그대로", () => {
    const own = row("/Users/me/Desktop/가게");
    const [g] = folderTree([own, row("/Users/me/Desktop/가게/메뉴판")], [own]);
    expect(g.nested).toBe(true);
    expect(g.subs).toEqual([]);
  });

  it("홈에서 연 대화가 있어도 홈 아래 폴더를 홈으로 묶지 않음", () => {
    expect(shape([row("/Users/me/Projects/앱"), row("/Users/me")])).toEqual(["앱[1]", "me[1]"]);
  });

  it("깊은 폴더는 한 단계만, 이름은 상대 경로", () => {
    const rows = [row("/Users/me/Projects/앱"), row("/Users/me/Projects/앱/packages/화면"), row("/Users/me/Projects/앱/서버")];
    expect(shape(rows)).toEqual(["앱[1](packages/화면, 서버)"]);
  });

  it("이름 앞부분만 같은 형제는 조상이 아님", () => {
    const rows = [row("/Users/me/Projects/app"), row("/Users/me/Projects/app-web")];
    expect(shape(rows)).toEqual(["Projects(app, app-web)"]);
  });

  it("딸린 대화는 사본 폴더가 아니라 원래 폴더 아래", () => {
    const a = row("/Users/me/Projects/앱");
    const kid = row("/Users/me/Library/Calcifer/spaces/w1/앱", { parent: a.id, origin: a.folder, origin_name: "앱" });
    const [g] = folderTree([kid, a]);
    expect(folderTree([kid, a])).toHaveLength(1);
    expect(g.head!.nodes[0].kids.map((k) => k.id)).toEqual([kid.id]);
  });

  it("순서 고정: 새 대화를 만들어도 묶음·하위 폴더 자리가 그대로", () => {
    const old = [row("/Users/me/Desktop/가게/메뉴판"), row("/Users/me/Desktop/가게/홈페이지"), row("/Users/me/Desktop/가게"), row("/Users/me/Projects/앱")];
    const names = (rows: Row[]) => folderTree(rows).map((g) => [g.name, ...g.subs.map((s) => s.name)].join(">"));
    const before = names(old);
    expect(names([row("/Users/me/Desktop/가게/홈페이지"), row("/Users/me/Projects/앱"), ...old])).toEqual(before);
    // 엔진 순서(앞일수록 최근에 만든 대화)대로, 처음 쓰기 시작한 때가 늦은 폴더가 위
    expect(before).toEqual(["가게>메뉴판>홈페이지", "앱"]);
  });

  it("검색으로 걸러도 묶음 모양은 그대로, 빈 하위 폴더는 빠짐", () => {
    const blog = row("/Users/me/Projects/웹/블로그");
    const rows = [blog, row("/Users/me/Projects/웹/쇼핑몰")];
    expect(shape(rows, [blog])).toEqual(["웹(블로그)"]);
    expect(shape(rows, [])).toEqual([]);
  });

  it("같은 이름이 두 번 보이면 괄호로 부모 이름", () => {
    const rows = [row("/Users/me/회사/app"), row("/Users/me/개인/app")];
    expect(shape(rows)).toEqual(["app (회사)[1]", "app (개인)[1]"]);
  });

  it("Windows 경로: 구분자와 대소문자를 가리지 않고 묶음", () => {
    const rows = [row("C:\\Users\\me\\Projects\\Web\\Blog"), row("c:\\users\\me\\projects\\web\\Shop"), row("C:\\Users\\me\\Desktop\\a")];
    expect(shape(rows)).toEqual(["Web(Blog, Shop)", "a[1]"]);
    expect(norm("C:\\Users\\Me\\")).toBe("c:/users/me");
  });

  it("하위 폴더 시간은 그 폴더 대화 중 가장 최근", () => {
    const rows = [row("/Users/me/Desktop/가게/메뉴판", { updated: 50 }), row("/Users/me/Desktop/가게/메뉴판", { updated: 90 }), row("/Users/me/Desktop/가게")];
    expect(folderTree(rows)[0].subs[0].updated).toBe(90);
  });
});

describe("tildePath", () => {
  it("홈을 ~ 로 줄임", () => {
    expect(tildePath("/Users/me/Desktop/가게")).toBe("~/Desktop/가게");
    expect(tildePath("C:\\Users\\me\\Projects")).toBe("~\\Projects");
    expect(tildePath("/Users/meme")).toBe("~");
    expect(tildePath("/Volumes/외장/a")).toBe("/Volumes/외장/a");
  });
});
