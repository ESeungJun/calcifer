// 영어 사전(이슈 246). 영역마다 파일을 나눠 두고 여기서 합친다.
// 키는 화면 코드에 쓴 한국어 문장 그대로, 값은 영어. {이름} 자리는 그대로 둔다.
// 하나·여럿이 다른 문장은 ["1 file", "{n} files"] 처럼 배열로 쓴다(vars.n 으로 고름).
import type { Dict } from "../index.svelte";
import app from "./app";
import chat from "./chat";
import panels from "./panels";
import settings from "./settings";
import boxes from "./boxes";

/** 영역별 사전. 같은 문장은 영역이 달라도 같은 번역이어야 한다(i18n.test 가 확인) */
export const parts: Record<string, Dict> = { app, chat, panels, settings, boxes };

const all: Dict = Object.assign({}, ...Object.values(parts));
export default all;
