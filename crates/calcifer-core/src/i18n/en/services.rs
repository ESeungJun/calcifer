//! 설치·연결·확장(install·skillshop·extensions·connections·mcp*·browse·policy·imports)
pub const ENTRIES: &[(&str, &str)] = &[
    (
        "받은 파일이 공식 파일과 달라서 안전을 위해 설치하지 않았어요. 잠시 뒤 다시 눌러 주세요.",
        "The downloaded file doesn't match the official one, so it wasn't installed to keep you safe. Please try again in a moment.",
    ),
    (
        "배포처에 연결하지 못했어요. 인터넷 연결을 확인한 뒤 다시 눌러 주세요.",
        "Couldn't reach the download server. Check your internet connection and try again.",
    ),
    (
        "받는 중에 응답이 끊겼어요. 인터넷 연결을 확인한 뒤 다시 눌러 주세요.",
        "The download was interrupted. Check your internet connection and try again.",
    ),
    ("설치를 취소했어요.", "Installation canceled."),
    (
        "그래도 안 되면 '직접 설치하는 방법'을 따라 주세요.",
        "If it still doesn't work, follow the manual installation steps.",
    ),
    (
        "배포처의 파일 목록을 읽지 못했어요. 잠시 뒤 다시 눌러 주세요.",
        "Couldn't read the file list from the download server. Please try again in a moment.",
    ),
    (
        "이 컴퓨터 종류는 자동 설치를 할 수 없어요. {manual}",
        "This computer type can't be installed automatically. {manual}",
    ),
    (
        "배포처의 파일 목록이 올바르지 않아요. 잠시 뒤 다시 눌러 주세요.",
        "The file list from the download server isn't valid. Please try again in a moment.",
    ),
    (
        "공식 배포처 주소가 아니에요.",
        "That isn't the official download address.",
    ),
    (
        "공식 배포처가 아닌 곳으로 넘겨져서 받지 않았어요.",
        "The download was redirected to an unofficial site, so it wasn't downloaded.",
    ),
    (
        "받을 파일이 예상보다 커서 멈췄어요. 잠시 뒤 다시 눌러 주세요.",
        "The file is larger than expected, so the download stopped. Please try again in a moment.",
    ),
    (
        "내려받을 폴더를 만들지 못했어요: {e}",
        "Couldn't create the download folder: {e}",
    ),
    (
        "받은 파일을 저장하지 못했어요: {e}",
        "Couldn't save the downloaded file: {e}",
    ),
    (
        "배포처에서 올바른 버전을 받지 못했어요. 잠시 뒤 다시 눌러 주세요.",
        "Couldn't get a valid version from the download server. Please try again in a moment.",
    ),
    (
        "이 컴퓨터 종류는 아직 자동 설치를 지원하지 않아요. {manual}",
        "Automatic installation isn't supported on this computer type yet. {manual}",
    ),
    ("받는 중이에요({pct}%)", "Downloading ({pct}%)"),
    ("받는 중이에요", "Downloading"),
    ("받은 파일을 확인 중이에요", "Checking the downloaded file"),
    (
        "설치가 너무 오래 걸려 멈췄어요. 다시 눌러 주세요. {manual}",
        "The installation took too long and stopped. Please try again. {manual}",
    ),
    (
        "설치하지 못했어요. 다시 눌러 보고, {manual}",
        "Couldn't install. Try again, and if it still doesn't work, {manual}",
    ),
    (
        "{name} 가 이미 설치돼 있어요.",
        "{name} is already installed.",
    ),
    (
        "설치를 시작하지 못했어요. 다시 눌러 주세요.",
        "Couldn't start the installation. Please try again.",
    ),
    ("설치 프로그램을 받는 중이에요", "Downloading the installer"),
    (
        "공식 설치 프로그램을 받지 못했어요. 잠시 뒤 다시 눌러 주세요.",
        "Couldn't get the official installer. Please try again in a moment.",
    ),
    (
        "설치는 끝났지만 {name} 를 찾지 못했어요. Calcifer 를 다시 열어 주세요.",
        "The installation finished, but {name} wasn't found. Please reopen Calcifer.",
    ),
    ("{name} 설치를 마쳤어요.", "{name} is installed."),
    ("먼저 설치해 주세요.", "Please install it first."),
    (
        "로그인을 시작하지 못했어요. 다시 눌러 주세요.",
        "Couldn't start signing in. Please try again.",
    ),
    ("로그인을 취소했어요.", "Sign-in canceled."),
    (
        "로그인했어요. 이제 보내면 돼요.",
        "Signed in. You can send messages now.",
    ),
    (
        "로그인하지 못했어요. 계정이 없으면 로그인 창에서 만들 수 있어요. 계속 안 되면 '직접 로그인하는 방법'을 봐 주세요.",
        "Couldn't sign in. If you don't have an account, you can create one in the sign-in window. If it still doesn't work, see the manual sign-in steps.",
    ),
    (
        "로그인이 너무 오래 걸려 멈췄어요. 다시 눌러 주세요.",
        "Signing in took too long and stopped. Please try again.",
    ),
    ("글·문서", "Writing"),
    ("마케팅", "Marketing"),
    ("자료 정리", "Organizing data"),
    ("보고서 다듬기", "Polish a report"),
    (
        "쓴 글을 결론 먼저, 짧은 문장으로 다듬어요. 바꾼 곳을 따로 알려 줘요.",
        "Rewrites your text with the conclusion first and short sentences. It tells you what it changed.",
    ),
    (
        "/report-polish 이번 주 보고서.docx 다듬어 줘",
        "/report-polish Polish this week's report.docx",
    ),
    (
        "---\nname: report-polish\ndescription: 보고서·안내문 같은 업무 글을 결론 먼저, 짧은 문장으로 다듬을 때 쓴다. \"다듬어 줘\", \"보고서 수정해 줘\" 요청에.\n---\n\n# 보고서 다듬기\n\n1. 글의 목적과 읽을 사람을 한 줄로 적는다. 모르면 먼저 묻는다.\n2. 맨 앞에 결론(무엇을 정했는지·무엇을 부탁하는지)을 두 줄 안으로 둔다.\n3. 한 문장에 한 가지만 쓰고, 같은 뜻을 두 번 쓰지 않는다.\n4. 숫자·날짜·이름은 원문 그대로 두고 지어내지 않는다.\n5. 수정한 글 아래에 '바꾼 곳'을 3~5줄로 적는다.\n",
        "---\nname: report-polish\ndescription: Use when polishing a work document such as a report or notice so the conclusion comes first and sentences are short. For requests like \"polish this\" or \"fix my report\".\n---\n\n# Polish a report\n\n1. Write the purpose of the text and who will read it in one line. If you don't know, ask first.\n2. Put the conclusion (what was decided or what is being requested) at the very top, in two lines or fewer.\n3. Say one thing per sentence, and never say the same thing twice.\n4. Keep numbers, dates, and names exactly as in the original. Never make them up.\n5. Under the revised text, list what you changed in 3 to 5 lines under \"What changed\".\n",
    ),
    ("회의록 정리", "Organize meeting notes"),
    (
        "메모나 녹취 글을 정한 것·할 일(누가·언제까지)·남은 질문으로 나눠 정리해요.",
        "Turns notes or a transcript into decisions, to-dos (who and by when), and open questions.",
    ),
    (
        "/meeting-notes 회의 메모.txt 정리해 줘",
        "/meeting-notes Organize my meeting notes.txt",
    ),
    (
        "---\nname: meeting-notes\ndescription: 회의 메모·녹취 글을 회의록으로 정리할 때 쓴다. \"회의록\", \"회의 정리\" 요청에.\n---\n\n# 회의록 정리\n\n다음 순서로 쓴다.\n\n## 한 줄 요약\n## 정한 것\n- 정한 내용 한 줄씩\n## 할 일\n| 할 일 | 누가 | 언제까지 |\n## 남은 질문\n\n- 메모에 없는 담당자·날짜는 비워 두고 '확인 필요'라고 적는다. 지어내지 않는다.\n- 말한 사람 이름은 메모에 있는 대로 쓴다.\n",
        "---\nname: meeting-notes\ndescription: Use when turning meeting notes or a transcript into meeting minutes. For requests like \"meeting minutes\" or \"organize this meeting\".\n---\n\n# Organize meeting notes\n\nWrite in this order.\n\n## One-line summary\n## Decisions\n- One line per decision\n## To-dos\n| To-do | Who | By when |\n## Open questions\n\n- If the notes don't name an owner or a date, leave it blank and write \"needs checking\". Never make it up.\n- Write speakers' names exactly as they appear in the notes.\n",
    ),
    ("SNS 글 세 가지 버전", "Three versions of a social post"),
    (
        "같은 소식을 짧게·친근하게·정보 위주로 세 가지 버전으로 써요. 글자 수도 알려 줘요.",
        "Writes the same news in three versions: short, friendly, and info-focused. It also gives the character count.",
    ),
    (
        "/sns-variants 다음 주 신메뉴 출시 소식",
        "/sns-variants News about next week's new menu launch",
    ),
    (
        "---\nname: sns-variants\ndescription: 가게·제품 소식을 SNS 게시 글로 여러 버전 쓸 때 쓴다. \"인스타 글\", \"홍보 글\", \"SNS 글\" 요청에.\n---\n\n# SNS 글 세 가지 버전\n\n1. 소식에서 꼭 들어갈 것(무엇·언제·어디·가격)을 먼저 뽑는다. 빠진 것이 있으면 묻는다.\n2. 세 버전을 쓴다: A 짧게(두 줄), B 친근하게(이야기하듯), C 정보 위주(목록).\n3. 버전마다 글자 수와 어울리는 해시태그 3~5개를 붙인다.\n4. 과장 광고(최고·유일·무조건)는 쓰지 않는다.\n",
        "---\nname: sns-variants\ndescription: Use when writing several versions of a social media post about news from a shop or product. For requests like \"Instagram post\", \"promo post\", or \"social post\".\n---\n\n# Three versions of a social post\n\n1. First pull out what must be included (what, when, where, price). Ask if anything is missing.\n2. Write three versions: A short (two lines), B friendly (like telling a story), C info-focused (a list).\n3. Add the character count and 3 to 5 fitting hashtags to each version.\n4. Don't use exaggerated claims (best, only, guaranteed).\n",
    ),
    ("상세페이지 문구", "Product page copy"),
    (
        "제품 정보를 제목·장점 세 가지·자주 묻는 질문으로 바꿔 상세페이지 문구를 써요.",
        "Turns product details into a title, three benefits, and common questions for a product page.",
    ),
    (
        "/product-copy 제품 정보.md 로 상세페이지 문구 써 줘",
        "/product-copy Write product page copy from product info.md",
    ),
    (
        "---\nname: product-copy\ndescription: 제품 정보로 판매 상세페이지 문구를 쓸 때 쓴다. \"상세페이지\", \"제품 소개 글\" 요청에.\n---\n\n# 상세페이지 문구\n\n## 제목(20자 안팎) 3안\n## 장점 세 가지\n- 장점마다 제목 한 줄 + 설명 두 줄. 사는 사람이 얻는 것으로 쓴다.\n## 자주 묻는 질문 3개\n## 주의할 점\n\n- 제품 정보에 없는 효능·수치는 쓰지 않는다. 필요하면 '확인 필요'로 남긴다.\n",
        "---\nname: product-copy\ndescription: Use when writing sales product page copy from product details. For requests like \"product page\" or \"product description\".\n---\n\n# Product page copy\n\n## Title (about 20 characters), 3 options\n## Three benefits\n- For each benefit, one title line plus two lines of explanation. Write it as what the buyer gets.\n## 3 common questions\n## Things to watch out for\n\n- Don't write effects or numbers that aren't in the product details. If needed, leave \"needs checking\".\n",
    ),
    ("표 요약", "Summarize a table"),
    (
        "엑셀·CSV 표를 읽고 합계·많은 것·눈에 띄는 변화를 짧은 보고로 정리해요.",
        "Reads an Excel or CSV table and sums it up in a short report: totals, the biggest items, and notable changes.",
    ),
    (
        "/table-summary 11월 매출.xlsx 요약해 줘",
        "/table-summary Summarize November sales.xlsx",
    ),
    (
        "---\nname: table-summary\ndescription: 엑셀·CSV 표를 읽고 요약 보고를 만들 때 쓴다. \"표 요약\", \"매출 정리\", \"엑셀 분석\" 요청에.\n---\n\n# 표 요약\n\n1. 표의 열 이름과 행 수를 먼저 적는다.\n2. 합계·평균, 가장 큰 것 3개, 지난 기간과 비교한 변화를 계산한다. 계산은 표에서 직접 하고 어림하지 않는다.\n3. 결과를 '한눈에 요약'(세 줄) → '숫자'(표) → '눈여겨볼 점' 순서로 쓴다.\n4. 빈 칸·이상한 값이 있으면 따로 알려 준다.\n",
        "---\nname: table-summary\ndescription: Use when reading an Excel or CSV table and writing a summary report. For requests like \"summarize this table\", \"sales summary\", or \"analyze this spreadsheet\".\n---\n\n# Summarize a table\n\n1. First write down the column names and the number of rows.\n2. Calculate totals and averages, the top 3 items, and the change compared with the previous period. Calculate directly from the table, never estimate.\n3. Write the result in this order: \"At a glance\" (three lines), \"Numbers\" (a table), \"Worth noting\".\n4. If there are blank cells or odd values, point them out separately.\n",
    ),
    ("파일 이름 정리 계획", "File rename plan"),
    (
        "폴더의 파일 이름을 '날짜_내용' 꼴로 맞추는 계획을 표로 먼저 보여 주고, 확인받은 뒤 바꿔요.",
        "Shows a table of the plan to rename files in a folder to a 'date_content' pattern first, then renames them after you confirm.",
    ),
    (
        "/file-rename-plan 이 폴더 사진 이름 정리해 줘",
        "/file-rename-plan Tidy up the photo names in this folder",
    ),
    (
        "---\nname: file-rename-plan\ndescription: 폴더 안 파일 이름을 한 규칙으로 맞출 때 쓴다. \"파일 이름 정리\", \"이름 바꿔 줘\" 요청에.\n---\n\n# 파일 이름 정리 계획\n\n1. 바꾸기 전에 '지금 이름 → 새 이름' 표를 먼저 보여 준다.\n2. 규칙은 'YYYY-MM-DD_내용' 을 기본으로 하고, 날짜는 파일 이름·만든 날짜 순서로 찾는다.\n3. 같은 새 이름이 생기면 뒤에 (2)를 붙인다. 파일을 지우지 않는다.\n4. 확인받은 뒤에만 바꾼다.\n",
        "---\nname: file-rename-plan\ndescription: Use when renaming the files in a folder to follow one rule. For requests like \"tidy up file names\" or \"rename these\".\n---\n\n# File rename plan\n\n1. Before renaming, first show a \"current name -> new name\" table.\n2. Use 'YYYY-MM-DD_content' by default, and find the date from the file name first, then the created date.\n3. If two files would get the same new name, add (2) to the end. Never delete files.\n4. Rename only after the user confirms.\n",
    ),
    (
        "모음에 없는 스킬이에요.",
        "That skill isn't in the collection.",
    ),
    (
        "스킬 폴더를 만들지 못했어요: {e}",
        "Couldn't create the skill folder: {e}",
    ),
    ("스킬을 쓰지 못했어요: {e}", "Couldn't write the skill: {e}"),
    (
        "링크(바로 가기)라서 이 폴더 밖을 가리킬 수 있어요. 옮기거나 AI 로 보내지 않아요",
        "This is a link (shortcut) and may point outside this folder, so it isn't moved or sent to the AI",
    ),
    (
        "머리말이 닫히지 않았어요(맨 위 --- 가 하나뿐이에요)",
        "The header isn't closed (there is only one --- at the top)",
    ),
    (
        "머리말 첫 줄이 들여 쓰여 있어요",
        "The first line of the header is indented",
    ),
    (
        "머리말에서 읽을 수 없는 줄이 있어요: {shown}",
        "The header has a line that can't be read: {shown}",
    ),
    (
        "파일을 읽지 못했어요({reason})",
        "Couldn't read the file ({reason})",
    ),
    (
        "머리말(맨 위 --- 사이 name·description)이 없어서 AI 가 언제 쓸지 몰라요",
        "There is no header (name and description between the --- lines at the top), so the AI won't know when to use it",
    ),
    (
        "이름({name})이 폴더 이름({stem})과 달라요",
        "The name ({name}) doesn't match the folder name ({stem})",
    ),
    ("이름(name)이 비어 있어요", "The name is empty"),
    (
        "설명이 너무 짧아요. 언제 쓰는지 한 문장으로 적어 주세요",
        "The description is too short. Write in one sentence when to use it",
    ),
    (
        "설명(description)이 없어서 AI 가 언제 쓸지 몰라 거의 쓰이지 않아요",
        "There is no description, so the AI won't know when to use it and will rarely use it",
    ),
    ("모든 폴더", "all folders"),
    ("이 폴더", "this folder"),
    (
        "같은 이름의 스킬가 {n}개 있어요({place}). 어느 것이 쓰일지 헷갈려요",
        "There are {n} skills with the same name ({place}). It's unclear which one will be used",
    ),
    (
        "같은 이름의 에이전트가 {n}개 있어요({place}). 어느 것이 쓰일지 헷갈려요",
        "There are {n} agents with the same name ({place}). It's unclear which one will be used",
    ),
    ("옮길 자리를 알 수 없어요", "Can't tell where to move it"),
    (
        "{path} 에 같은 이름이 있어요",
        "{path} already has one with the same name",
    ),
    (
        "calcifer-new(링크라서 설치하지 않았어요)",
        "calcifer-new (not installed because it's a link)",
    ),
    (
        "{name}(거치는 폴더가 링크라서 설치하지 않았어요)",
        "{name} (not installed because a folder on the way is a link)",
    ),
    (
        "{name}(읽지 못했어요: {reason})",
        "{name} (couldn't read: {reason})",
    ),
    ("{name}(안에 링크가 있어요)", "{name} (contains a link)"),
    (
        "{name}(같은 이름이 이미 있어요)",
        "{name} (one with the same name already exists)",
    ),
    (
        "{name}(옮기지 못했어요: {reason})",
        "{name} (couldn't move: {reason})",
    ),
    ("주소의 열쇠", "key in the address"),
    ("폴더 경로", "Folder path"),
    ("값 {num}", "Value {num}"),
    ("붙여 넣은 글이 비어 있어요.", "The pasted text is empty."),
    (
        "'{name}' 설정에 프로그램이 켜지는 방식을 바꾸는 값({keys})이 들어 있어요. 안전을 위해 이 설정은 받지 않아요. \
             사이트의 원래 설정을 다시 복사해 주세요.",
        "The settings for '{name}' contain a value ({keys}) that changes how programs start. For safety, these settings aren't accepted. Please copy the original settings from the site again.",
    ),
    (
        "연결 설정을 찾지 못했어요. 사이트의 설정 JSON 이나 `npx …`·`claude mcp add …` 명령, \
                    또는 https:// 주소를 그대로 붙여 넣어 주세요.",
        "Couldn't find any connection settings. Please paste the site's settings JSON, an `npx …` or `claude mcp add …` command, or an https:// address as it is.",
    ),
    (
        "할 수 있는 일이 많아서 앞의 일부만 확인했어요.",
        "There are many things it can do, so only the first part was checked.",
    ),
    (
        "이 연결은 옛 방식(SSE)이라 미리 켜 볼 수 없어요. '확인 없이 저장'으로 저장하면 Claude Code 로 쓸 때 켜져요.",
        "This connection uses the old method (SSE), so it can't be tried out beforehand. If you save it with 'Save without checking', it will start when you use it with Claude Code.",
    ),
    (
        "'{name}' 설정에 프로그램이 켜지는 방식을 바꾸는 값({keys})이 들어 있어 켜지 않았어요.",
        "The settings for '{name}' contain a value ({keys}) that changes how programs start, so it wasn't started.",
    ),
    (
        "{secs}초 동안 답이 없었어요. 인터넷 연결을 확인하고 다시 해 주세요.",
        "No answer for {secs} seconds. Check your internet connection and try again.",
    ),
    (
        "'{command}' 이(가) 이 컴퓨터에 없어요. {what} 를 설치한 뒤 다시 확인해 주세요.{more}",
        "'{command}' isn't on this computer. Install {what}, then check again.{more}",
    ),
    (
        "연결을 확인하지 못했어요.",
        "Couldn't check the connection.",
    ),
    (
        "붙여 넣은 설정이 맞는지 확인해 주세요.",
        "Check that the pasted settings are correct.",
    ),
    (
        "열쇠({keys})가 맞는지 확인해 주세요.",
        "Check that the key ({keys}) is correct.",
    ),
    (
        "연결이 켜지자마자 꺼졌어요. {hint}",
        "The connection shut down right after starting. {hint}",
    ),
    (
        "연결이 켜지자마자 꺼졌어요. 붙여 넣은 설정이 맞는지 확인해 주세요.",
        "The connection shut down right after starting. Check that the pasted settings are correct.",
    ),
    (
        "연결이 첫 인사를 받지 않았어요.",
        "The connection didn't accept the first greeting.",
    ),
    (
        "연결이 할 수 있는 일 목록을 주지 않았어요. 설정이 맞는지 확인해 주세요.",
        "The connection didn't give a list of what it can do. Check that the settings are correct.",
    ),
    ("알 수 없음", "Unknown"),
    (
        "주소가 다른 곳({place})으로 옮겨졌어요. 열쇠를 지키려고 따라가지 않았어요. 사이트에서 새 주소를 확인해 주세요.",
        "The address moved to another place ({place}). It wasn't followed, to protect your key. Check the site for the new address.",
    ),
    (
        "열쇠가 맞지 않아요. 사이트에서 새 열쇠(토큰)를 받아 다시 넣어 주세요.",
        "The key isn't correct. Get a new key (token) from the site and enter it again.",
    ),
    (
        "이 연결은 브라우저 로그인이 필요해요. '브라우저로 로그인'을 눌러 주세요. \
             사이트에 열쇠(API 토큰)로 쓰는 방법이 있으면 그 설정을 붙여 넣어도 돼요.",
        "This connection needs a browser sign-in. Press 'Sign in with browser'. If the site lets you use a key (API token) instead, you can paste that setup too.",
    ),
    (
        "주소에 연결이 없어요. 주소를 다시 확인해 주세요.",
        "There is no connection at this address. Check the address again.",
    ),
    (
        "연결이 오류로 답했어요({code}). 잠시 뒤 다시 해 주세요.",
        "The connection answered with an error ({code}). Please try again in a moment.",
    ),
    (
        "주소에 닿지 못했어요. 인터넷 연결과 주소를 확인해 주세요.",
        "Couldn't reach the address. Check your internet connection and the address.",
    ),
    (
        "연결의 답을 읽지 못했어요. MCP 주소가 맞는지 확인해 주세요.",
        "Couldn't read the connection's answer. Check that the MCP address is correct.",
    ),
    ("답을 찾지 못했어요", "Couldn't find the answer"),
    (
        "이 연결은 브라우저 로그인으로 쓰지 않아요. 열쇠(토큰)를 넣어 주세요.",
        "This connection isn't used with a browser sign-in. Enter a key (token).",
    ),
    (
        "연결 이름이 로그인에 쓸 수 없는 꼴이에요. 영문·숫자로 시작하는 이름으로 다시 추가해 주세요.",
        "The connection name can't be used for signing in. Add it again with a name that starts with a letter or number.",
    ),
    (
        "Codex 는 옛 방식(SSE) 주소 연결에 로그인하지 못해요.",
        "Codex can't sign in to address connections that use the old method (SSE).",
    ),
    ("로그인을 시작하지 못했어요.", "Couldn't start signing in."),
    (
        "먼저 이 AI 를 설치해 주세요.",
        "Please install this AI first.",
    ),
    (
        "로그인 준비 폴더를 만들지 못했어요.",
        "Couldn't create the folder needed for signing in.",
    ),
    ("연결 도우미", "Connection helper"),
    (
        "연결 도우미 폴더를 만들지 못했어요.",
        "Couldn't create the connection helper folder.",
    ),
    (
        "지금 상태: 이 연결은 지워졌어요. 설정 › 도구 연결에서 다시 추가해야 해요.",
        "Current state: this connection was removed. It has to be added again under Settings › Tool connections.",
    ),
    (
        "지금 상태: 아직 채우지 않은 칸이 있어요({labels}).",
        "Current state: some fields are still empty ({labels}).",
    ),
    (
        "지금 상태: 칸은 다 채웠고 연결 확인은 아직 통과하지 못했어요.",
        "Current state: all fields are filled, and the connection check hasn't passed yet.",
    ),
    (
        "지금 상태: 연결됐어요. 도구 {n}개를 쓸 수 있어요.",
        "Current state: connected. {n} tools are available.",
    ),
    (
        "로그인하지 못했어요. 다시 눌러 주세요.",
        "Couldn't sign in. Please try again.",
    ),
    ("로그인하지 못했어요: {line}", "Couldn't sign in: {line}"),
    (
        "로그인을 너무 오래 기다려 멈췄어요. 다시 눌러 주세요.",
        "Waited too long for the sign-in and stopped. Please try again.",
    ),
    (
        "웹사이트 주소(https://…)만 허용할 수 있어요.",
        "Only website addresses (https://…) can be allowed.",
    ),
    (
        "'{input}' 은 사이트 주소로 읽지 못했어요. 예: naver.com",
        "Couldn't read '{input}' as a site address. Example: example.com",
    ),
    (
        "관리자 정책 파일을 읽지 못해 웹 검색·스킬·도구 연결을 잠갔어요. 관리자에게 알려 주세요.",
        "The admin policy file couldn't be read, so web search, skills, and tool connections are locked. Please tell your admin.",
    ),
    (
        "\n\n(길어서 여기까지만 가져왔어요)",
        "\n\n(Only the first part was imported because it was long)",
    ),
    (
        "{mine}   ·   {tool}에서 가져옴",
        "{mine}   ·   Imported from {tool}",
    ),
    (
        "이 폴더의 .gemini/settings.json 에 실행을 바꾸는 설정이 있어 Gemini CLI 로 열지 않았어요. 그 파일을 확인하거나 다른 AI 를 골라 주세요.",
        "This folder's .gemini/settings.json changes how Gemini CLI runs, so Calcifer didn't open it with Gemini CLI. Check that file or choose another AI.",
    ),
    (
        "이 폴더의 {name} 에 AI 연결을 바꾸는 값이 있어 Gemini CLI 로 열지 않았어요. 그 값을 지우거나 다른 AI 를 골라 주세요.",
        "This folder's {name} changes where the AI connects, so Calcifer didn't open it with Gemini CLI. Remove that value or choose another AI.",
    ),
    (
        "상위 폴더의 {path} 에 AI 연결을 바꾸는 값이 있어 Gemini CLI 로 열지 않았어요. 그 값을 지우거나 다른 폴더·다른 AI 를 골라 주세요.",
        "{path} in a parent folder changes where the AI connects, so Calcifer didn't open it with Gemini CLI. Remove that value, or choose another folder or AI.",
    ),
    (
        "Gemini CLI 응답을 확인하세요.",
        "Check the Gemini CLI response.",
    ),
    (
        "Node.js 와 함께 깔리는 npm 을 찾지 못했어요. Node.js 를 공식 배포처(nodejs.org)에서 다시 설치해 주세요.",
        "Couldn't find npm, which comes with Node.js. Reinstall Node.js from the official site (nodejs.org).",
    ),
    (
        "이미 Node.js 를 받고 있어요. 끝날 때까지 기다려 주세요.",
        "Node.js is already downloading. Please wait until it finishes.",
    ),
    (
        "Gemini CLI 를 설치하려면 Node.js 20 이상이 필요해요. 위 'Node.js 설치하기'를 먼저 눌러 주세요.",
        "Installing Gemini CLI needs Node.js 20 or later. Click 'Install Node.js' above first.",
    ),
    (
        "Gemini 설정 파일(~/.gemini/settings.json)을 읽지 못해 로그인을 시작하지 않았어요. 그 파일을 고친 뒤 다시 눌러 주세요.",
        "Couldn't read the Gemini settings file (~/.gemini/settings.json), so sign-in didn't start. Fix that file, then click again.",
    ),
    (
        "로그인하지 못했어요. 브라우저에서 구글 계정 로그인을 끝까지 마쳤는지 보고 다시 눌러 주세요.",
        "Couldn't sign in. Check that you finished the Google sign-in in your browser, then click again.",
    ),
    (
        "이 컴퓨터에서는 설치 창을 띄울 수 없어요. git 내려받기 페이지에서 설치해 주세요.",
        "This computer can't open the installer. Install git from the git download page.",
    ),
    (
        "설치 창을 띄우지 못했어요. 다시 눌러 주세요.",
        "Couldn't open the installer. Click again.",
    ),
    (
        "이 컴퓨터에서는 설치 창을 띄울 수 없어요. Node.js 내려받기 페이지에서 설치해 주세요.",
        "This computer can't open the installer. Install Node.js from the Node.js download page.",
    ),
    (
        "Node.js {version} 설치 창을 띄웠어요. 설치 창에서 끝까지 진행한 뒤 '다시 확인'을 눌러 주세요.",
        "Opened the Node.js {version} installer. Finish it, then click 'Check again'.",
    ),
    (
        "GitHub 연결 프로그램(gh)을 먼저 설치해 주세요.",
        "Install the GitHub connector (gh) first.",
    ),
    ("GitHub 에 로그인했어요.", "Signed in to GitHub."),
    (
        "이 컴퓨터에서는 앱이 받아 둘 수 없어요. 설치 안내 페이지를 봐 주세요.",
        "The app can't download it on this computer. Please see the install guide.",
    ),
    ("파일을 쓰지 못했어요: {e}", "Couldn't write the file: {e}"),
    (
        "GitHub 연결 프로그램(gh)이 이미 있어요. 이어서 GitHub 에 로그인해 주세요.",
        "The GitHub connection program (gh) is already here. Next, sign in to GitHub.",
    ),
    (
        "내 폴더를 찾지 못했어요.",
        "Couldn't find your home folder.",
    ),
    (
        "GitHub 연결 프로그램(gh) {version} 을 준비했어요. 이어서 GitHub 에 로그인해 주세요.",
        "The GitHub connection program (gh) {version} is ready. Next, sign in to GitHub.",
    ),
    (
        "'{path}' 에 이미 gh 파일이 있어요. 그 파일을 지우거나 고친 뒤 다시 눌러 주세요.",
        "There's already a gh file at '{path}'. Remove or fix it, then click again.",
    ),
    (
        "앱이 받아 둔 gh 가 아니라서 바꾸지 않았어요. 설치한 방법으로 업데이트해 주세요.",
        "Calcifer didn't install this gh, so it was left as is. Update it the way you installed it.",
    ),
    (
        "지금 쓰는 gh 가 가장 새 버전이에요.",
        "Your gh is already the latest version.",
    ),
    (
        "gh 를 바꾸지 못했어요. gh 를 쓰는 일이 끝난 뒤 다시 눌러 주세요.",
        "Couldn't replace gh. Wait until nothing is using it, then click again.",
    ),
    (
        "gh 를 {version} 으로 업데이트했어요.",
        "Updated gh to {version}.",
    ),
    (
        "이미 gh 를 받고 있어요. 끝날 때까지 기다려 주세요.",
        "gh is already downloading. Please wait until it finishes.",
    ),
    (
        "GitHub 로그인을 마치지 못했어요. 다시 눌러 주세요.",
        "Couldn't finish signing in to GitHub. Click again.",
    ),
    (
        "코드를 쓸 수 있는 시간(15분)이 지났어요. 다시 눌러 주세요.",
        "The code expired after 15 minutes. Click again.",
    ),
    (
        "Gemini CLI 에는 아직 도구를 연결하지 않아요.",
        "Tools can't be connected to Gemini CLI yet.",
    ),
    (
        "Gemini CLI 실행 준비 파일을 쓰지 못했어요. 다시 보내 주세요.",
        "Couldn't prepare Gemini CLI to run. Please send again.",
    ),
    ("계정 이름을 적어 주세요.", "Please enter an account name."),
    (
        "계정 이름은 {n}자까지 적을 수 있어요.",
        "Account names can be up to {n} characters.",
    ),
    (
        "계정 목록을 저장하지 못했어요: {e}",
        "Couldn't save the account list: {e}",
    ),
    (
        "이 서비스는 아직 계정을 여러 개 두지 못해요.",
        "This service can't have more than one account yet.",
    ),
    (
        "계정은 서비스마다 {n}개까지 추가할 수 있어요.",
        "You can add up to {n} accounts per service.",
    ),
    ("그 계정을 찾지 못했어요.", "Couldn't find that account."),
    (
        "고른 계정을 찾지 못했어요. 입력창에서 계정을 다시 골라 주세요.",
        "Couldn't find the chosen account. Please pick an account again in the message box.",
    ),
    (
        "계정 폴더를 만들지 못했어요: {e}",
        "Couldn't create the account folder: {e}",
    ),
    (
        "계정 이름에 줄바꿈 같은 특수 문자는 넣을 수 없어요.",
        "Account names can't contain special characters such as line breaks.",
    ),
    (
        "이 계정으로 로그인 중이에요. 로그인을 끝내거나 취소한 뒤 지워 주세요.",
        "This account is signing in. Finish or cancel the sign-in, then remove it.",
    ),
    (
        "일하는 대화가 끝난 뒤 지워 주세요.",
        "Remove it after the conversations that are working finish.",
    ),
    (
        "토큰은 대화에 적지 말고 입력창 위 연결 칸에 넣어 주세요. 대화에 적으면 AI 서비스로 전송돼요.",
        "Don't type tokens into the chat. Put them in the connection box above the input. Anything typed in the chat is sent to the AI service.",
    ),
    (
        "연결 주소가 바뀌었어요. 설정 › 도구 연결에서 확인해 주세요.",
        "The connection's address has changed. Check it under Settings › Connections.",
    ),
    (
        "지금 상태: 브라우저 로그인으로 연결됐어요. 로그인한 AI 도구의 대화에서 쓸 수 있어요.",
        "Current state: connected through a browser sign-in. It can be used in chats with the AI tool that signed in.",
    ),
    (
        "지금 상태: 아직 브라우저 로그인을 하지 않았어요. 연결 칸의 '브라우저로 로그인'을 눌러야 해요.",
        "Current state: not signed in yet. The user needs to press 'Sign in with browser' in the connection box.",
    ),
    (
        "연결 도우미 대화에서는 작업 공간을 만들 수 없어요. 보통 대화에서 해 주세요.",
        "You can't create a workspace from a connection helper chat. Do it from a regular chat.",
    ),
    (
        "이 연결은 사이트 로그인이 필요해요. 사이트에 열쇠(API 토큰)로 쓰는 방법이 있으면 그 설정을 붙여 넣어 주세요.",
        "This connection needs a sign-in on the site. If the site lets you use a key (API token), paste that setup instead.",
    ),
];
