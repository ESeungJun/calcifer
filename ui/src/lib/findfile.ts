// 폴더 안 파일 이름 찾기(이슈 160). 이미 읽어 둔 폴더 구조(api.tree)에서 이름으로 거른다.
// 맥은 파일 이름의 한글을 자모로 나눠(NFD) 저장하므로 찾는 글과 이름을 모두 NFC 로 맞춰 비교한다.
import type { Node } from "../app";

const norm = (s: string) => s.normalize("NFC").toLowerCase();

/** 이름에 찾는 글이 든 항목과, 그 항목이 든 폴더들(구조를 그대로 보이게). 글이 비면 그대로 */
export function findNodes(nodes: Node[], query: string): Node[] {
  const q = norm(query.trim());
  if (!q) return nodes;
  const words = q.split(/\s+/);
  const keep = new Set<string>();
  for (const n of nodes) {
    const name = norm(n.name);
    if (!words.every((w) => name.includes(w))) continue;
    const rel = n.rel.normalize("NFC");
    keep.add(rel);
    const parts = rel.split("/");
    for (let i = 1; i < parts.length; i++) keep.add(parts.slice(0, i).join("/"));
  }
  return nodes.filter((n) => keep.has(n.rel.normalize("NFC")));
}
