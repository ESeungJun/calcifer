// 폴더별 목록의 묶음 계산(이슈 363). 규칙은 .claude/skills/calcifer-folder-list 가 원본이다.
// 폴더 → 대화 → 딸린 대화(이슈 327) 위에, 한 상위 폴더 안의 작업 폴더를 그 상위 폴더 아래로 한 번 더 묶는다.
// 화면 없이 시험할 수 있게 계산만 여기에 둔다. 목록을 그릴 때 디스크는 읽지 않고 대화가 가진 경로만 본다.
import type { Row } from "../app";

/** 대화 하나와 그 아래 딸린 대화 */
export type Node = { row: Row; kids: Row[] };
/** 대화가 있는 폴더 하나 */
export type Folder = {
  /** 엔진이 준 경로 그대로(새 대화를 열 때 쓴다) */
  folder: string;
  /** 보일 이름. 하위 폴더면 묶음 머리 기준 상대 경로 */
  name: string;
  repo: boolean;
  nodes: Node[];
  /** 보이는 줄 전부(딸린 대화 포함) */
  rows: Row[];
  /** 이 폴더 대화 중 가장 최근에 바뀐 때(초) */
  updated: number;
};
/** 묶음 하나: 머리 폴더(대화가 있으면)와 하위 폴더들 */
export type Group = {
  /** 머리 폴더 경로. 접기 상태의 키 */
  key: string;
  name: string;
  /** 머리 폴더 자체의 대화. 형제 둘을 부모 이름으로 묶었고 부모에서 대화한 적이 없으면 null */
  head: Folder | null;
  subs: Folder[];
  /** 묶음 안 보이는 줄 전부(가장 급한 상태 계산용) */
  rows: Row[];
  /** 하위 폴더가 있는 묶음인지. 검색으로 거르기 전 전체 목록으로 정해 검색 중에도 머리 모양이 그대로다 */
  nested: boolean;
};

/** 대화가 속한 폴더: 딸린 대화(사본 폴더에서 일함)는 원래 폴더로 본다(이슈 327) */
const homeOf = (r: Row): string => r.origin ?? r.folder;

/** 비교용 경로: 구분자를 / 로, 끝 / 를 떼고, Windows 경로는 대소문자를 가리지 않는다 */
export function norm(path: string): string {
  let p = path.replaceAll("\\", "/");
  while (p.length > 1 && p.endsWith("/") && !/^[A-Za-z]:\/$/.test(p)) p = p.slice(0, -1);
  return /^[A-Za-z]:/.test(p) ? p.toLowerCase() : p;
}

/** 부모 경로. 맨 위면 null */
export function dirOf(key: string): string | null {
  const i = key.lastIndexOf("/");
  if (i < 0 || key === "/" || /^[a-z]:\/?$/i.test(key)) return null;
  if (i === 0) return "/";
  if (/^[a-z]:$/i.test(key.slice(0, i))) return key.slice(0, i + 1);
  return key.slice(0, i);
}

const HOME = /^(\/Users\/[^/]+|\/home\/[^/]+|[a-z]:\/users\/[^/]+)/i;
// 홈 아래 넓은 폴더. 새 폴더 기본 자리(문서/Calcifer, src-tauri commands.rs make_folder)도 넓은 폴더로 본다:
// 거기로 묶으면 처음 쓰는 사람의 폴더가 전부 한 묶음에 몰린다.
// 클라우드 폴더(OneDrive 가 옮긴 바탕화면·문서, iCloud Drive, ~/Library/CloudStorage 의 드라이브, Dropbox)도 같다
// i18n-ok: 경로 이름과 맞춰 보는 낱말(화면 글 아님)
const BASIC = "desktop|documents|downloads|pictures|movies|music|videos|바탕 ?화면|문서|다운로드|사진|동영상|음악";
const WIDE_UNDER_HOME = new RegExp(
  "^/(" +
    [
      `(${BASIC})`,
      `(${BASIC})/calcifer`,
      `onedrive[^/]*(/(${BASIC}))?(/calcifer)?`,
      "dropbox[^/]*",
      "library/mobile documents/com~apple~clouddocs(/(desktop|documents))?",
      // i18n-ok: 경로 이름(화면 글 아님)
      "library/cloudstorage(/[^/]+(/(my drive|내 드라이브|shared drives|공유 드라이브))?)?",
    ].join("|") +
    ")$",
  "i",
);

/** 묶음 머리가 되면 관계없는 폴더가 섞이는 넓은 폴더: 맨 위, 홈, 홈 바로 아래 기본 폴더, 디스크 맨 위 */
export function isWide(key: string): boolean {
  if (key === "/" || /^[a-z]:\/?$/i.test(key)) return true;
  if (/^\/(users|home|volumes)$/i.test(key) || /^[a-z]:\/users$/i.test(key) || /^\/volumes\/[^/]+$/i.test(key)) return true;
  const home = key.match(HOME);
  if (!home) return false;
  const rest = key.slice(home[0].length);
  return rest === "" || WIDE_UNDER_HOME.test(rest);
}

const isUnder = (child: string, parent: string) => child !== parent && child.startsWith(parent.endsWith("/") ? parent : `${parent}/`);

/** 경로의 마지막 이름 */
const baseName = (path: string) => path.replaceAll("\\", "/").replace(/\/+$/, "").split("/").pop() || path;

/** 마우스를 올리면 보일 경로: 홈은 ~ 로 줄인다 */
export function tildePath(path: string): string {
  return path.replace(/^(\/Users\/[^/]+|\/home\/[^/]+|[A-Za-z]:\\Users\\[^\\]+|[A-Za-z]:\/Users\/[^/]+)(?=$|[\\/])/i, "~");
}

/**
 * 묶음을 만든다. 구조와 순서는 전체 목록(all)으로, 보이는 줄은 검색으로 거른 목록(shown)으로 정한다:
 * 검색 중에도 묶음 모양과 자리가 바뀌지 않게.
 * all 은 엔진이 준 순서 그대로(앞일수록 최근에 만든 대화)다.
 */
export function folderTree(all: Row[], shown: Row[] = all): Group[] {
  // 1. 대화 → 딸린 대화(이슈 327). 딸린 줄이 되는 조건: 부모가 보이고, 그 부모는 딸린 대화가 아니다.
  //    그 밖(깊은 단계·자기 자신·순환)은 폴더 바로 아래에 둬 줄이 사라지지 않게 한다
  const byId = new Map(shown.map((r) => [r.id, r]));
  const under = (r: Row) => {
    const p = r.parent && r.parent !== r.id ? byId.get(r.parent) : undefined;
    return p && !(p.parent && p.parent !== p.id && byId.has(p.parent)) ? p : undefined;
  };
  const folders = new Map<string, Folder>();
  const nodes = new Map<string, Node>();
  for (const r of shown) {
    const top = under(r) ?? r; // 딸린 줄은 부모의 폴더에 든다
    const key = norm(homeOf(top));
    if (!folders.has(key)) {
      folders.set(key, { folder: homeOf(top), name: top.origin_name ?? top.folder_name, repo: !!top.repo, nodes: [], rows: [], updated: 0 });
    }
    if (top !== r) continue;
    const node = { row: r, kids: [] };
    nodes.set(r.id, node);
    folders.get(key)!.nodes.push(node);
  }
  for (const r of shown) {
    const p = under(r);
    if (p) nodes.get(p.id)!.kids.push(r);
  }
  for (const f of folders.values()) f.rows = f.nodes.flatMap((n) => [n.row, ...n.kids]);

  // 2. 전체 목록의 폴더: 자리(가장 오래된 대화, 이슈 303), 경로, 최근 시간
  const rank = new Map<string, number>();
  const path = new Map<string, string>();
  const updated = new Map<string, number>();
  all.forEach((r, i) => {
    const key = norm(homeOf(r));
    rank.set(key, i); // 뒤일수록 오래된 대화: 마지막 값이 그 폴더의 가장 오래된 대화
    if (!path.has(key)) path.set(key, homeOf(r));
    updated.set(key, Math.max(updated.get(key) ?? 0, r.updated ?? 0));
  });
  for (const [key, f] of folders) {
    // 전체 목록에 없는 줄(보통은 없음)도 묶음에서 빠지지 않게 자리·경로를 채운다
    if (!rank.has(key)) rank.set(key, -1);
    if (!path.has(key)) path.set(key, f.folder);
    f.updated = updated.get(key) ?? Math.max(0, ...f.rows.map((r) => r.updated ?? 0));
  }
  const keys = [...new Set([...rank.keys()])];

  // 3. 뿌리: 목록에 있는 가장 위 조상(넓은 폴더는 조상으로 치지 않음). 넓은 폴더 자신은 늘 혼자다
  const rootOf = new Map<string, string>();
  for (const k of keys) {
    if (isWide(k)) {
      rootOf.set(k, k);
      continue;
    }
    const up = keys.filter((a) => !isWide(a) && isUnder(k, a)).sort((a, b) => a.length - b.length)[0];
    rootOf.set(k, up ?? k);
  }
  // 4. 같은 부모를 가진 뿌리가 둘 이상이고 그 부모가 넓은 폴더가 아니면 부모로 묶는다
  const roots = [...new Set(rootOf.values())].filter((r) => !isWide(r));
  const siblings = new Map<string, number>();
  for (const r of roots) {
    const p = dirOf(r);
    if (p && !isWide(p)) siblings.set(p, (siblings.get(p) ?? 0) + 1);
  }
  const headOf = (k: string) => {
    const r = rootOf.get(k)!;
    const p = dirOf(r);
    return !isWide(r) && p && (siblings.get(p) ?? 0) >= 2 ? p : r;
  };

  // 5. 묶음으로 모은다. 머리 폴더 경로는 엔진이 준 경로에서 잘라 원래 글자를 지킨다
  const groups = new Map<string, { key: string; path: string; members: string[] }>();
  for (const k of keys) {
    const h = headOf(k);
    if (!groups.has(h)) {
      const own = path.get(h);
      const p = own ?? path.get(k)!.replaceAll("\\", "/").replace(/\/+$/, "").slice(0, h.length);
      groups.set(h, { key: h, path: own ?? p, members: [] });
    }
    groups.get(h)!.members.push(k);
  }
  const groupRank = (g: { members: string[] }) => Math.max(...g.members.map((m) => rank.get(m) ?? -1));
  const out: Group[] = [];
  for (const g of [...groups.values()].sort((a, b) => groupRank(a) - groupRank(b))) {
    const head = folders.get(g.key) ?? null;
    const subs = g.members
      .filter((m) => m !== g.key && folders.has(m))
      .sort((a, b) => (rank.get(a) ?? -1) - (rank.get(b) ?? -1))
      .map((m) => {
        const f = folders.get(m)!;
        const rel = f.folder.replaceAll("\\", "/").slice(g.path.replaceAll("\\", "/").replace(/\/+$/, "").length + 1);
        return { ...f, name: rel || f.name };
      });
    if (!head && !subs.length) continue; // 검색으로 다 걸러짐
    const nested = g.members.some((m) => m !== g.key);
    const name = head && !nested ? head.name : baseName(g.path);
    out.push({ key: g.path, name, head, subs, rows: [...(head?.rows ?? []), ...subs.flatMap((s) => s.rows)], nested });
  }

  // 6. 같은 이름이 두 번 보이면 뒤에 괄호로 부모 이름을 붙인다
  const count = new Map<string, number>();
  for (const g of out) count.set(g.name, (count.get(g.name) ?? 0) + 1);
  for (const g of out) {
    const parent = g.key.replaceAll("\\", "/").replace(/\/+$/, "").split("/").slice(-2, -1)[0];
    if ((count.get(g.name) ?? 0) > 1 && parent) g.name = `${g.name} (${parent})`;
  }
  return out;
}
