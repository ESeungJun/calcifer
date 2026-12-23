// 앱 안 설치(gh·Node.js)의 진행과 결과를 화면 부품 밖에 둔다(이슈 428).
// 부품 안에 두면 오른쪽 칸을 바꿨다 돌아올 때 진행 표시를 잃고, 다시 누르면 '이미 받는 중' 오류가 났다.
import { api, errText } from "../app";
import { ui } from "./store.svelte";

type Kind = "gh" | "node";
/** 엔진이 아직 받는 중인지 다시 묻는 간격(ms). 이 화면이 시작하지 않은 받기를 이어 볼 때만 쓴다 */
const POLL = 1000;

class Install {
  busy = $state(false);
  /** 마지막 결과 글. 다시 시작하거나 clear 하면 지운다 */
  msg = $state<{ text: string; err: boolean } | null>(null);
  /** 끝난 횟수(취소·실패 빼고). 화면이 이것을 보고 상태를 다시 읽는다 */
  done = $state(0);

  constructor(
    private kind: Kind,
    private start: () => Promise<string | null>,
    private stop: () => Promise<void>,
  ) {}

  /** 받기를 시작한다. 이미 받는 중이면 아무것도 하지 않는다 */
  async run() {
    if (this.busy) return;
    this.busy = true;
    this.msg = null;
    try {
      const text = await this.start();
      if (text === null) return; // 취소는 실패가 아니니 처음 화면으로
      this.msg = { text, err: false };
      if (this.kind === "gh") ui.say(text); // 끝나면 로그인 안내로 넘어가 이 글을 보일 자리가 없다
      this.finish();
    } catch (e) {
      this.msg = { text: errText(e), err: true };
    } finally {
      this.busy = false;
    }
  }

  cancel() {
    this.stop().catch((e) => ui.say(errText(e), true));
  }

  clear() {
    if (!this.busy) this.msg = null;
  }

  /** 화면이 새로 불러와져 진행을 잊었어도, 엔진이 받는 중이면 이어서 보여 준다 */
  async sync() {
    if (this.busy || !(await this.running())) return;
    if (this.busy) return; // 묻는 사이에 시작했다
    this.busy = true;
    while (await this.running()) await new Promise((r) => setTimeout(r, POLL));
    this.busy = false;
    this.finish();
  }

  private finish() {
    ui.prsCache = {}; // gh 가 없다고 받아 둔 검토 요청 상태는 더는 맞지 않는다
    this.done += 1;
  }

  private async running() {
    const r = await api.installsRunning().catch(() => null);
    return !!r?.[this.kind];
  }
}

export const installs = {
  gh: new Install("gh", () => api.ghInstall(), () => api.ghInstallCancel()),
  /** 앱이 받아 둔 gh 를 새 버전으로 바꾸기(이슈 417). 엔진에서는 gh 받기와 한 자리를 쓴다 */
  ghUpdate: new Install("gh", () => api.ghUpdate(), () => api.ghInstallCancel()),
  node: new Install("node", () => api.nodeInstall(), () => api.nodeInstallCancel()),
};
