// 답을 소리로 듣기(이슈 134). 웹뷰의 음성 합성(speechSynthesis)을 쓰고, 한 번에 한 답만 읽는다.
// 글은 화면에 그린 HTML 에서 글자만 뽑아 읽는다(마크다운 기호를 소리 내지 않게)

class Speaker {
  /** 지금 읽고 있는 답의 열쇠(대화 id:자리). 없으면 null */
  now = $state<string | null>(null);

  get ok(): boolean {
    return typeof window !== "undefined" && "speechSynthesis" in window && typeof SpeechSynthesisUtterance !== "undefined";
  }

  toggle(key: string, html: string | null, body: string) {
    if (!this.ok) return;
    if (this.now === key) {
      this.stop();
      return;
    }
    window.speechSynthesis.cancel();
    const text = html ? (new DOMParser().parseFromString(html, "text/html").body.textContent ?? "") : body;
    const u = new SpeechSynthesisUtterance(text.trim());
    u.lang = "ko-KR";
    u.onend = () => this.now === key && (this.now = null);
    u.onerror = () => this.now === key && (this.now = null);
    this.now = key;
    window.speechSynthesis.speak(u);
  }

  stop() {
    if (this.ok) window.speechSynthesis.cancel();
    this.now = null;
  }
}

export const speaker = new Speaker();
