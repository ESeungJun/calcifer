// 파일을 바깥 앱으로 열기(이슈 418). 파일 칸과 말풍선 첨부가 같은 흐름을 쓴다:
// 실행되는 파일이면 묻고, 그 밖의 실패(옮겨졌거나 지워짐)는 알린다. 실패를 조용히 삼키지 않는다.
import { api, errText } from "../app";
import { t } from "../i18n/index.svelte";
import { ui } from "./store.svelte";

export async function openOutside(id: string, path: string, name: string): Promise<void> {
  try {
    await api.openFile(id, path);
  } catch (e) {
    if (errText(e) !== "runnable") return void ui.say(errText(e), true);
    // 실행되는 파일은 열기 전에 묻는다(1.x RUNNABLE)
    if (await ui.ask(t("'{name}' 는 실행되는 파일이에요. 열면 이 컴퓨터에서 실행돼요. 열까요?", { name }), t("열기"), t("취소"))) {
      await api.openFile(id, path, true).catch((err) => ui.say(errText(err), true));
    }
  }
}
