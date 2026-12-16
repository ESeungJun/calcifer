import { expect, it } from "vitest";
import { findNodes } from "./findfile";
import type { Node } from "../app";

const n = (rel: string, dir = false): Node => ({ rel, name: rel.split("/").at(-1)!, dir, depth: rel.split("/").length - 1 });

it("이름으로 찾고 든 폴더를 남긴다, 맥의 자모 이름·대소문자·여러 낱말도(이슈 160)", () => {
  const nodes = [n("자료", true), n("자료/사진", true), n("자료/사진/매장 사진.PNG".normalize("NFD")), n("자료/가격표.xlsx"), n("README.md")];
  expect(findNodes(nodes, "").length).toBe(5);
  expect(findNodes(nodes, "  사진 ").map((x) => x.rel)).toEqual(["자료", "자료/사진", "자료/사진/매장 사진.PNG".normalize("NFD")]);
  expect(findNodes(nodes, "매장 png").map((x) => x.name.normalize("NFC"))).toEqual(["자료", "사진", "매장 사진.PNG"]);
  expect(findNodes(nodes, "readme").map((x) => x.rel)).toEqual(["README.md"]);
  expect(findNodes(nodes, "없는 이름")).toEqual([]);
});
