// 파일 이름 → 종류(이슈 185). 오른쪽 파일 목록이 종류마다 다른 아이콘을 붙이는 데 쓴다.
// 확장자로만 고른다(내용은 읽지 않음). 모르는 것은 "file".
import type { IconName } from "./Icon.svelte";

export type FileKind =
  | "image" | "code" | "web" | "data" | "sheet" | "slide" | "pdf" | "doc" | "audio" | "video" | "archive" | "file";

const EXT: Record<Exclude<FileKind, "file">, string> = {
  image: "png jpg jpeg gif webp svg ico icns heic heif bmp tif tiff avif",
  code: "rs py js mjs cjs ts tsx jsx java kt kts swift go c h cc cpp hpp cs rb php sh zsh bash fish ps1 bat cmd sql svelte vue css scss sass less lua dart r scala m",
  web: "html htm",
  data: "json jsonc json5 yaml yml toml xml ini cfg conf env lock plist",
  sheet: "xlsx xls xlsm csv tsv numbers ods",
  slide: "pptx ppt key odp",
  pdf: "pdf",
  doc: "md markdown txt rtf doc docx hwp hwpx pages odt log",
  audio: "mp3 wav m4a aac flac ogg",
  video: "mp4 mov avi mkv webm m4v",
  archive: "zip tar gz tgz bz2 xz 7z rar dmg pkg",
};
const BY_EXT = new Map<string, FileKind>(
  Object.entries(EXT).flatMap(([k, list]) => list.split(" ").map((e) => [e, k as FileKind] as const)),
);
/** 확장자 없는 이름 중 흔한 것 */
const BY_NAME: Record<string, FileKind> = {
  readme: "doc", license: "doc", licence: "doc", changelog: "doc", authors: "doc", notice: "doc",
  makefile: "code", dockerfile: "code", gemfile: "code", procfile: "code",
};

export function fileKind(name: string): FileKind {
  const lower = name.toLowerCase();
  const dot = lower.lastIndexOf(".");
  // ".env" 처럼 점으로 시작하는 이름은 점 뒤를 확장자로 본다
  const ext = dot >= 0 ? lower.slice(dot + 1) : "";
  if (ext && BY_EXT.has(ext)) return BY_EXT.get(ext)!;
  const stem = dot > 0 ? lower.slice(0, dot) : lower;
  return BY_NAME[stem] ?? "file";
}

export const KIND_ICON: Record<FileKind, IconName> = {
  image: "fileImage", code: "fileCode", web: "fileWeb", data: "fileData", sheet: "fileSheet", slide: "fileSlide",
  pdf: "filePdf", doc: "fileText", audio: "fileAudio", video: "fileVideo", archive: "fileArchive", file: "file",
};
