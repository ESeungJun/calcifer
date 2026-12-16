// 앱 안 업데이트 목록(latest.json, 이슈 251)을 만든다. 릴리스 워크플로의 publish 단계가 부른다.
//   node scripts/release/latest-json.mjs <버전> <폴더>   → 표준 출력에 latest.json
// 폴더에서 서명 파일(.sig)이 붙은 업데이트 파일을 찾아 플랫폼마다 주소와 서명을 적는다.
// 앱(tauri-plugin-updater)은 서명을 확인하고, 서명에 적힌 버전이 이 목록의 버전과 같을 때만 설치한다.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const REPO = "ESeungJun/calcifer";

/** 업데이트 파일 이름 → 플랫폼(이름은 release.yml 이 정한다) */
export const FILES = {
  "Calcifer-mac-apple-silicon.app.tar.gz": "darwin-aarch64",
  "Calcifer-mac-intel.app.tar.gz": "darwin-x86_64",
  "Calcifer-windows-update.exe": "windows-x86_64",
};

/** files: { 파일 이름: 서명(.sig 내용) } */
export function manifest(version, files, date = new Date()) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`버전이 x.y.z 꼴이 아니에요: ${version}`);
  const platforms = {};
  for (const [name, sig] of Object.entries(files)) {
    const target = FILES[name];
    if (!target) continue;
    const signature = String(sig).trim();
    if (!signature) throw new Error(`${name} 의 서명이 비었어요`);
    platforms[target] = { signature, url: `https://github.com/${REPO}/releases/download/v${version}/${name}` };
  }
  if (!Object.keys(platforms).length) throw new Error("서명된 업데이트 파일이 없어요");
  return { version, notes: `Calcifer ${version}`, pub_date: date.toISOString(), platforms };
}

function main() {
  const [version, dir] = process.argv.slice(2);
  if (!version || !dir) {
    console.error("쓰는 법: node scripts/release/latest-json.mjs <버전> <폴더>");
    process.exit(2);
  }
  const files = {};
  for (const name of readdirSync(dir)) {
    if (FILES[name] && readdirSync(dir).includes(`${name}.sig`)) files[name] = readFileSync(join(dir, `${name}.sig`), "utf8");
  }
  console.log(JSON.stringify(manifest(version, files), null, 2));
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) main();
