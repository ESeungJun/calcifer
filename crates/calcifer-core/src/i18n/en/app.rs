//! 앱 명령(src-tauri)
pub const ENTRIES: &[(&str, &str)] = &[
    (
        "알림이 이렇게 와요. 답이 끝나거나 확인이 필요할 때 보여 드려요.",
        "Notifications will look like this. You'll see one when an answer is done or needs your OK.",
    ),
    (
        "알림을 보내지 못했어요. 시스템 설정 › 알림에서 Calcifer 가 허용돼 있는지 확인해 주세요.",
        "Couldn't send a notification. Check that Calcifer is allowed in System Settings › Notifications.",
    ),
    (
        "PDF 창을 만들지 못했어요: {e}",
        "Couldn't create the PDF window: {e}",
    ),
    (
        "PDF 를 만드는 데 너무 오래 걸려요. 웹페이지로 내보내 주세요.",
        "Making the PDF is taking too long. Export it as a web page instead.",
    ),
    (
        "PDF 를 만들지 못했어요: {reason}",
        "Couldn't create the PDF: {reason}",
    ),
    ("PDF 를 만들지 못했어요.", "Couldn't create the PDF."),
    (
        "PDF 로 바로 내보내기는 맥에서만 돼요. 웹페이지로 내보낸 뒤 브라우저에서 인쇄 → PDF 로 저장해 주세요.",
        "Exporting straight to PDF only works on Mac. Export as a web page, then print it to PDF from your browser.",
    ),
    (
        "받는 파일이 너무 커서 그만뒀어요. 릴리스 페이지에서 직접 받아 주세요.",
        "Stopped because the download was too large. Please download it from the releases page.",
    ),
    (
        "받은 파일의 서명이 맞지 않아 설치하지 않았어요. 릴리스 페이지에서 직접 받아 주세요.",
        "The downloaded file's signature didn't match, so it wasn't installed. Please download it from the releases page.",
    ),
    (
        "받은 파일이 알려 준 버전과 달라 설치하지 않았어요. 릴리스 페이지에서 직접 받아 주세요.",
        "The downloaded file doesn't match the announced version, so it wasn't installed. Please download it from the releases page.",
    ),
    (
        "새 버전을 받지 못했어요. 인터넷 연결을 확인하고 다시 해 주세요.",
        "Couldn't download the new version. Check your internet connection and try again.",
    ),
    (
        "이 컴퓨터에 맞는 업데이트 파일이 아직 없어요. 릴리스 페이지에서 직접 받아 주세요.",
        "There's no update file for this computer yet. Please download it from the releases page.",
    ),
    ("업데이트하지 못했어요: {other}", "Couldn't update: {other}"),
    (
        "{n}개 대화가 작업 중이에요. 다시 켜면 하던 일이 멈춰서, 끝난 뒤 업데이트해 주세요.",
        "{n} chat is still working. Restarting would stop its work, so update after it finishes.\u{1f}{n} chats are still working. Restarting would stop their work, so update after they finish.",
    ),
    (
        "이 버전은 앱 안 업데이트를 쓰지 않아요. 릴리스 페이지에서 받아 주세요.",
        "This version doesn't update inside the app. Please download it from the releases page.",
    ),
    (
        "앱 안에서 받을 새 버전을 찾지 못했어요. 릴리스 페이지에서 받아 주세요.",
        "Couldn't find a new version to download in the app. Please download it from the releases page.",
    ),
    (
        "{reason} Calcifer 를 다시 켜 주세요.",
        "{reason} Please restart Calcifer.",
    ),
    ("업데이트를 시작하지 못했어요", "Couldn't start the update"),
    ("대화를 찾지 못했어요.", "Couldn't find that chat."),
    ("일하는 대화가 없어요", "No chats are working"),
    (
        "{n}개 대화가 확인을 기다려요",
        "{n} chat is waiting for your OK\u{1f}{n} chats are waiting for your OK",
    ),
    (
        "{n}개 대화가 작업 중이에요",
        "{n} chat is working\u{1f}{n} chats are working",
    ),
    (
        "{n}개 대화가 작업 중이에요(확인 기다림 {w}개)",
        "{n} chat is working ({w} waiting for your OK)\u{1f}{n} chats are working ({w} waiting for your OK)",
    ),
    (
        "{n}개 대화가 아직 작업 중이에요. 끝내면 하던 일이 멈춰요.",
        "{n} chat is still working. Quitting will stop its work.\u{1f}{n} chats are still working. Quitting will stop their work.",
    ),
    ("메뉴 막대", "menu bar"),
    ("작업 표시줄 오른쪽 아래", "bottom right of the taskbar"),
    ("Calcifer 열기", "Open Calcifer"),
    ("끝내기", "Quit"),
    ("Calcifer 끝내기", "Quit Calcifer"),
    ("알겠어요", "Got it"),
    (
        "일이 다 끝나면 Calcifer 도 저절로 끝나요.",
        "Calcifer quits on its own when all the work is done.",
    ),
    (
        "완전히 끝내려면 아이콘 메뉴의 '끝내기'를 눌러요.",
        "To quit completely, choose Quit from the icon's menu.",
    ),
    (
        "Calcifer 가 {place}에서 계속 일해요",
        "Calcifer keeps working in the {place}",
    ),
    (
        "창을 닫아도 하던 일은 멈추지 않아요. {place}의 Calcifer 아이콘을 눌러 다시 열 수 있어요. {end}",
        "Closing the window doesn't stop the work. Click the Calcifer icon in the {place} to open it again. {end}",
    ),
    ("Calcifer 를 끝낼까요?", "Quit Calcifer?"),
    ("계속 일하기", "Keep working"),
    (
        "홈 폴더를 찾지 못했어요.",
        "Couldn't find your home folder.",
    ),
    ("홈 폴더를 찾지 못했어요", "Couldn't find your home folder"),
    (
        "그 대화를 찾지 못했어요. 지웠거나 옮겼을 수 있어요.",
        "Couldn't find that chat. It may have been deleted or moved.",
    ),
    ("{title} ({tool}에서)", "{title} (from {tool})"),
    (
        "Claude Code 를 찾지 못했어요. 설정 → AI 서비스에서 설치해 주세요.",
        "Couldn't find Claude Code. Install it in Settings → AI services.",
    ),
    (
        "다른 Calcifer(또는 예전 Moru)가 대화 기록을 쓰고 있어요. 그 앱을 닫은 뒤 다시 켜 주세요.",
        "Another Calcifer (or the old Moru) is using the chat history. Close it and open Calcifer again.",
    ),
    ("Calcifer 를 켤 수 없어요", "Calcifer can't start"),
    ("미리보기 ({page})", "Preview ({page})"),
    ("미리보기 — {chat} ({page})", "Preview — {chat} ({page})"),
    ("주소가 올바르지 않아요.", "That address isn't valid."),
    (
        "이 컴퓨터 안 주소만 미리 볼 수 있어요.",
        "Only addresses on this computer can be previewed.",
    ),
    (
        "미리보기 창을 옮기지 못했어요: {e}",
        "Couldn't move the preview window: {e}",
    ),
    (
        "미리보기 창을 열지 못했어요: {e}",
        "Couldn't open the preview window: {e}",
    ),
    (
        "첨부를 보관하지 못해 보내지 않았어요. ({e})",
        "Couldn't keep the attachments, so nothing was sent. ({e})",
    ),
    (
        "이 폴더에 설치했어요: {names}",
        "Installed in this folder: {names}",
    ),
    (
        "설치하지 않고 남겨 뒀어요: {names}",
        "Left uninstalled: {names}",
    ),
    (
        "다른 앱이 이미 이 단축키를 쓰고 있어 걸지 못했어요.",
        "Another app is already using this shortcut, so it couldn't be set.",
    ),
    ("작업할 폴더 고르기", "Choose a folder to work in"),
    (
        "폴더를 만들지 못했어요: {e}",
        "Couldn't create the folder: {e}",
    ),
    (
        "Windows 에서는 입력창을 누르고 Windows 키 + H 를 누르면 말로 입력할 수 있어요.",
        "On Windows, click the message box and press Windows key + H to dictate.",
    ),
    (
        "받아쓰기를 켜지 못했어요. 시스템 설정 → 키보드 → 받아쓰기를 켠 뒤 다시 눌러 주세요.",
        "Couldn't turn on dictation. Turn it on in System Settings → Keyboard → Dictation, then try again.",
    ),
    ("보낼 글을 적어 주세요.", "Please write a message to send."),
    (
        "관리자 정책으로 이 AI 는 쓸 수 없어요. 다른 AI 를 골라 주세요.",
        "Your administrator's policy doesn't allow this AI. Please choose another one.",
    ),
    (
        "서비스가 정한 모델을 써요. 잘 모르겠으면 이대로 두세요.",
        "Uses the model the service picks. If you're not sure, leave it as is.",
    ),
    ("저장할 수 없는 설정이에요.", "This setting can't be saved."),
    (
        "관리자 정책으로 잠긴 설정이에요.",
        "This setting is locked by your administrator's policy.",
    ),
    ("설정을 저장하지 못했어요.", "Couldn't save the setting."),
    (
        "새 버전을 확인하지 못했어요. 인터넷 연결을 확인해 주세요.",
        "Couldn't check for a new version. Check your internet connection.",
    ),
    ("알 수 없는 브랜치 일이에요.", "Unknown branch action."),
    ("알 수 없는 일이에요.", "Unknown action."),
    ("열지 못했어요: {e}", "Couldn't open it: {e}"),
    (
        "이 대화 폴더 밖의 파일은 열 수 없어요.",
        "Files outside this chat's folder can't be opened.",
    ),
    (
        "파일이 없어요. 되돌렸거나 지웠을 수 있어요.",
        "This file no longer exists. Its change was undone, or it was deleted.",
    ),
    ("열 수 없는 주소예요.", "This address can't be opened."),
    ("마크다운", "Markdown"),
    ("웹페이지", "Web page"),
    ("모르는 내보내기 형식이에요.", "Unknown export format."),
    ("대화 내보내기", "Export chat"),
    ("저장하지 못했어요: {e}", "Couldn't save it: {e}"),
    ("첨부할 파일 고르기", "Choose files to attach"),
    (
        "따로 된 작업 공간의 대화가 아니에요.",
        "This isn't a chat in a separate workspace.",
    ),
    (
        "작업 공간을 찾지 못했어요. 지웠을 수 있어요.",
        "Couldn't find the workspace. It may have been deleted.",
    ),
    (
        "작업 공간 안에서는 다시 나눌 수 없어요. 원래 대화에서 해 주세요.",
        "You can't split again inside a workspace. Do it in the original chat.",
    ),
    (
        "'읽기만' 폴더라 따로 된 작업 공간을 만들 수 없어요. 폴더 지침에서 바꿀 수 있어요.",
        "This folder is read-only, so a separate workspace can't be made. You can change that in folder instructions.",
    ),
    (
        "맡길 일을 적어 주세요.",
        "Please write the task to hand off.",
    ),
    (
        "안은 2~{max}개까지 받을 수 있어요.",
        "You can get 2 to {max} options.",
    ),
    ("안 {i}", "Option {i}"),
    (
        "나눈 일은 2~{max}개를 골라 주세요.",
        "Please pick 2 to {max} parts.",
    ),
    (
        "이 계획은 이미 나눠 맡겼어요.",
        "This plan has already been split up.",
    ),
    (
        "아직 작업 중이에요. 끝난 뒤 넣어 주세요.",
        "Still working. Please apply it after it finishes.",
    ),
    (
        "따로 된 작업 공간 대화에는 폴더를 붙일 수 없어요.",
        "You can't attach folders to a chat in a separate workspace.",
    ),
    (
        "맡길 폴더를 골라 주세요.",
        "Please choose the folders to hand off to.",
    ),
    (
        "이 계획은 이미 폴더마다 맡겼어요.",
        "This plan has already been handed off to each folder.",
    ),
    (
        "'{name}' 은 이 대화에 연결된 폴더가 아니에요. 먼저 폴더를 붙여 주세요.",
        "'{name}' isn't a folder linked to this chat. Attach the folder first.",
    ),
    (
        "'{name}' 폴더가 두 번 나왔어요.",
        "The folder '{name}' appears twice.",
    ),
    (
        "관리자 정책으로 도구 연결을 쓸 수 없어요.",
        "Your administrator's policy doesn't allow tool connections.",
    ),
    ("기억할 글을 적어 주세요.", "Please write what to remember."),
    (
        "개인정보나 비밀값처럼 보여서 기억하지 않았어요.",
        "This looks like personal info or a secret, so it wasn't remembered.",
    ),
    ("이미 기억하고 있어요.", "Already remembered."),
    (
        "더 기억할 자리가 없어요. 쓰지 않는 기억을 지운 뒤 다시 추가해 주세요.",
        "No room for more memories. Delete one you don't use, then try again.",
    ),
    (
        "기억을 저장하지 못했어요. 잠시 뒤 다시 해 주세요.",
        "Couldn't save the memory. Please try again in a moment.",
    ),
    (
        "연결 설정을 찾지 못했어요. 서비스 안내의 설정 JSON 이나 명령 줄을 그대로 붙여 넣어 주세요.",
        "Couldn't find a connection setup. Paste the setup JSON or command line from the service's instructions as is.",
    ),
    ("연결을 저장하지 못했어요.", "Couldn't save the connection."),
    (
        "도구 쓰는 방식을 저장하지 못했어요.",
        "Couldn't save how tools are used.",
    ),
    ("연결을 찾지 못했어요.", "Couldn't find the connection."),
    (
        "채울 칸을 찾지 못했어요.",
        "Couldn't find the field to fill in.",
    ),
    (
        "관리자 정책으로 쓸 수 없는 AI 도구예요.",
        "Your administrator's policy doesn't allow this AI tool.",
    ),
    ("목록에 없는 항목이에요.", "That item isn't in the list."),
    (
        "같은 이름이 이미 켜져 있어요. 하나를 지운 뒤 다시 해 주세요.",
        "Something with the same name is already on. Delete one, then try again.",
    ),
    (
        "다른 곳을 가리키는 링크라 바꾸지 않았어요.",
        "It's a link to somewhere else, so it wasn't changed.",
    ),
    ("바꾸지 못했어요: {reason}", "Couldn't change it: {reason}"),
    (
        "휴지통으로 옮기지 못했어요: {reason}",
        "Couldn't move it to the trash: {reason}",
    ),
    ("결과", "Results"),
    ("결과 공유 파일 저장", "Save results file to share"),
    (
        "'{n}' 스킬을 찾지 못했어요.",
        "Couldn't find the skill '{n}'.",
    ),
    (
        "스킬 폴더를 찾지 못했어요.",
        "Couldn't find the skill folder.",
    ),
    (
        "담을 것을 하나 이상 골라 주세요.",
        "Please choose at least one thing to include.",
    ),
    ("{name} 스킬.zip", "{name} skill.zip"),
    ("팀 꾸러미.zip", "Team pack.zip"),
    ("꾸러미 저장", "Save pack"),
    ("받은 꾸러미 열기", "Open a received pack"),
    ("먼저 꾸러미를 열어 주세요.", "Please open a pack first."),
    (
        "지침을 추가할 대화를 찾지 못했어요.",
        "Couldn't find the chat to add the instructions to.",
    ),
    (
        "예상하지 못한 문제로 멈췄어요. 다시 눌러 주세요.",
        "Stopped because of an unexpected problem. Please try again.",
    ),
    ("준비 중이에요", "Getting ready"),
];
