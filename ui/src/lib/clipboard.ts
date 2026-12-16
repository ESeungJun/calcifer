import { t } from "../i18n/index.svelte";
import { ui } from "./store.svelte";

/** 글을 클립보드에 넣는다. 됐으면 true, 안 되면 알림을 띄우고 false. */
export async function copyText(text: string, done?: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    if (done) ui.say(done);
    return true;
  } catch {
    ui.say(t("복사하지 못했어요."), true);
    return false;
  }
}
