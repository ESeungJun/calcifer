// 화면이 Rust 쪽 명령을 부르는 곳. 명령 이름은 src-tauri/src/lib.rs 와 맞춘다.
import { invoke } from "@tauri-apps/api/core";

export type AppInfo = { version: string; data_dir: string | null };

export function appInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}
