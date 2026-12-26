//! 기능(preview·teampack·cloud·lan·runbox·schedule·routes·memory·approve·phone·notice)
pub const ENTRIES: &[(&str, &str)] = &[
    (
        "git 이 없어요. 저장 기록 칸의 안내대로 설치해 주세요.",
        "git is not installed. Install it by following the steps in the History panel.",
    ),
    (
        "와이파이나 유선 네트워크에 연결돼 있지 않아요.",
        "This computer is not connected to Wi-Fi or a wired network.",
    ),
    (
        "주소를 열지 못했어요: {e}",
        "Could not open the address: {e}",
    ),
    ("없는 주소예요.", "This address does not exist."),
    ("답을 읽지 못했어요.", "Could not read the answer."),
    ("할 수 없는 요청이에요.", "This request is not supported."),
    ("너무 커요.", "This is too large."),
    (
        "코드가 지났거나 이미 썼어요. 컴퓨터에서 '휴대폰 추가'를 누르고 다시 찍어 주세요.",
        "This code has expired or was already used. Choose 'Add phone' on your computer and scan again.",
    ),
    (
        "컴퓨터와 연결이 끊겼어요. 컴퓨터가 켜져 있고 같은 와이파이인지 봐 주세요.",
        "Lost connection to your computer. Check that it is on and on the same Wi-Fi.",
    ),
    (
        "컴퓨터에 연결하지 못했어요",
        "Could not reach your computer",
    ),
    (
        "컴퓨터가 켜져 있고 같은 와이파이인지 봐 주세요. 그래도 안 되면 컴퓨터에서 설정, 모바일 연동을 열어 주세요.",
        "Check that your computer is on and on the same Wi-Fi. If it still fails, open Settings, then Mobile on your computer.",
    ),
    (
        "다음에도 보려면 이 페이지를 즐겨찾기에 넣어 주세요.",
        "Bookmark this page to open it again later.",
    ),
    (
        "더 오래된 대화는 컴퓨터에서 볼 수 있어요.",
        "Older chats are on your computer.",
    ),
    ("내 요청", "Your request"),
    ("답", "Answer"),
    ("끝내지 못했어요", "Could not finish"),
    (
        "여기서 시작하면 아래 일은 하지 않아요. 함께 하려면 컴퓨터에서 답해 주세요.",
        "If you start here, the following will be skipped. To include them, answer on your computer.",
    ),
    ("지울 파일: {names}", "Files to delete: {names}"),
    ("실행할 명령: {names}", "Commands to run: {names}"),
    (
        "끝난 뒤 컴퓨터에서 되돌릴 수 있어요.",
        "You can undo this later on your computer.",
    ),
    (
        "시작했어요. 파일만 바꿔요.",
        "Started. Only files will be changed.",
    ),
    (
        "컴퓨터에서 이미 답했거나 계획이 바뀌었어요.",
        "This was already answered on your computer, or the plan has changed.",
    ),
    ("꺼져 있어요.", "This is turned off."),
    (
        "끊었지만 저장하지 못했어요. 앱을 다시 켜면 되살아날 수 있어요. ({e})",
        "Disconnected, but could not save it. It may come back when you restart the app. ({e})",
    ),
    (
        "컴퓨터나 같은 와이파이의 휴대폰 화면에서 답해 주세요.",
        "Answer on your computer, or on your phone if it is on the same Wi-Fi.",
    ),
    ("컴퓨터에서 답해 주세요.", "Answer on your computer."),
    ("확인해 주세요", "Please review"),
    ("불러오는 중이에요.", "Loading..."),
    ("그대로 두었어요.", "Left as it is."),
    (
        "보내지 못했어요. 다시 눌러 주세요.",
        "Could not send. Please tap again.",
    ),
    (
        "무엇을 할지 목록을 읽지 못했어요",
        "Could not read the list of what will be done",
    ),
    ("없는 대화예요.", "This chat does not exist."),
    (
        "묶을 수 있는 휴대폰이 꽉 찼어요. 컴퓨터에서 하나를 끊어 주세요.",
        "You have reached the limit of paired phones. Disconnect one on your computer.",
    ),
    (
        "묶은 휴대폰을 저장하지 못했어요: {e}",
        "Could not save the paired phone: {e}",
    ),
    ("안드로이드 휴대폰", "Android phone"),
    ("다른 기기", "Other device"),
    ("휴대폰을 묶어 주세요", "Pair your phone"),
    (
        "컴퓨터의 Calcifer 에서 설정, 모바일 연동을 열고 QR 코드를 이 휴대폰의 카메라로 찍어 주세요.",
        "On your computer, open Settings, then Mobile in Calcifer and scan the QR code with this phone's camera.",
    ),
    ("이 휴대폰의 연결이 끊겼어요", "This phone was disconnected"),
    (
        "다시 보려면 컴퓨터에서 '휴대폰 추가'를 누르고 QR 코드를 찍어 주세요.",
        "To see your chats again, choose 'Add phone' on your computer and scan the QR code.",
    ),
    ("묶지 못했어요", "Could not pair"),
    (
        "개인 정보 보호 창에서는 연결을 기억하지 못해요. 보통 창에서 열어 주세요.",
        "Private windows cannot remember the connection. Please open this in a regular window.",
    ),
    ("대화 목록", "Chats"),
    (
        "아직 대화가 없어요. 컴퓨터에서 시작하면 여기에 보여요.",
        "No chats yet. Start one on your computer and it will show up here.",
    ),
    ("뒤로", "Back"),
    ("진행 중", "In progress"),
    ("순서를 기다려요", "Waiting for its turn"),
    ("새 답", "New answer"),
    ("실패", "Failed"),
    ("방금", "just now"),
    ("{n}분 전", "{n}m ago"),
    ("{n}시간 전", "{n}h ago"),
    ("{n}일 전", "{n}d ago"),
    (
        "앞의 글은 컴퓨터에서 볼 수 있어요.",
        "Earlier messages are on your computer.",
    ),
    (
        "사용량 한도에 닿아 멈췄어요. 자세한 것은 컴퓨터에서 봐 주세요.",
        "Stopped because the usage limit was reached. See your computer for details.",
    ),
    ("일하고 있어요", "Working on it"),
    ("외 {n}개", "and {n} more"),
    (
        "이 대화는 지금 볼 수 없어요.",
        "This chat is not available right now.",
    ),
    ("변경 시작", "Start changes"),
    ("파일만 바꾸고 시작", "Change files only"),
    ("그대로 두기", "Leave as is"),
    ("시작했어요.", "Started."),
    (
        "먼저 텔레그램을 묶어 주세요.",
        "Please pair Telegram first.",
    ),
    (
        "이 폴더는 아직 저장 기록을 남기지 않았어요. 저장 기록 칸에서 기록을 시작하고 GitHub 에 올려 주세요.",
        "This folder has no history yet. Start a history in the History panel and upload it to GitHub.",
    ),
    (
        "이 폴더의 git 설정에 명령을 실행하는 항목이 있어 넘기지 않아요.",
        "This folder's git settings include an entry that runs commands, so it will not be handed off.",
    ),
    (
        "GitHub 저장소와 이어져 있지 않아요. 클라우드는 GitHub 에 올린 기록에서 일을 시작해요.",
        "This folder is not connected to a GitHub repository. The cloud starts from the history uploaded to GitHub.",
    ),
    (
        "지난 기록 하나를 꺼내 보는 중이에요. 브랜치로 돌아간 뒤 넘겨 주세요.",
        "You are looking at an older checkpoint. Go back to a branch, then hand it off.",
    ),
    (
        "이 브랜치를 아직 GitHub 에 올리지 않았어요. 저장 기록 칸에서 '올리기'를 먼저 해 주세요.",
        "This branch has not been uploaded to GitHub yet. Use 'Upload' in the History panel first.",
    ),
    (
        "GitHub 에 아직 올리지 않은 기록이 {n}개 있어요. 클라우드는 올린 기록까지만 봐요. '올리기'를 먼저 해 주세요.",
        "{n} checkpoint has not been uploaded to GitHub yet. The cloud only sees what is uploaded. Use 'Upload' first.\u{1f}{n} checkpoints have not been uploaded to GitHub yet. The cloud only sees what is uploaded. Use 'Upload' first.",
    ),
    (
        "기록에 안 남긴 변경이 {n}개 있고, GitHub 에 아직 올리지 않은 것도 있어요. 변경을 기록으로 남긴 뒤 '올리기'를 눌러 주세요.",
        "{n} change is not saved in the history, and some history is not uploaded to GitHub yet. Save the change to the history, then use 'Upload'.\u{1f}{n} changes are not saved in the history, and some history is not uploaded to GitHub yet. Save the changes to the history, then use 'Upload'.",
    ),
    (
        "기록에 안 남긴 변경이 {n}개 있어요. 클라우드로 가져가지 않으니 기록을 남기고 올린 뒤 넘겨 주세요.",
        "{n} change is not saved in the history. The cloud will not take it, so save it to the history, upload, then hand off.\u{1f}{n} changes are not saved in the history. The cloud will not take them, so save them to the history, upload, then hand off.",
    ),
    (
        "클라우드는 claude.ai 계정(Pro·Max·Team 등)으로 로그인했을 때만 써요. 지금은 다른 방식(API 키 등)으로 로그인돼 있으니 claude.ai 계정으로 로그인해 주세요.",
        "The cloud works only when you are signed in with a claude.ai account (Pro, Max, Team, and so on). You are currently signed in another way (such as an API key), so sign in with a claude.ai account.",
    ),
    (
        "Claude Code 에 로그인돼 있지 않아요. claude.ai 계정으로 로그인해 주세요.",
        "You are not signed in to Claude Code. Sign in with a claude.ai account.",
    ),
    (
        "클라우드에서 할 일을 적어 주세요.",
        "Write what you want done in the cloud.",
    ),
    (
        "할 일은 {TASK_LIMIT}자까지 적어 주세요.",
        "Keep the task within {TASK_LIMIT} characters.",
    ),
    (
        "할 일을 문장으로 적어 주세요. 대화 주소·ID 만 적으면 새로 넘기지 않아요.",
        "Write the task as a sentence. A chat address or ID alone will not start a new handoff.",
    ),
    (
        "Claude Code 를 시작하지 못했어요: {e}",
        "Could not start Claude Code: {e}",
    ),
    (
        "Claude Code 출력을 읽지 못했어요.",
        "Could not read the output from Claude Code.",
    ),
    (
        "클라우드 대화를 만들지 못했어요. 3분 동안 답이 없었어요. 잠시 뒤 다시 해 주세요.",
        "Could not create the cloud chat. There was no answer for 3 minutes. Please try again in a moment.",
    ),
    (
        "클라우드가 GitHub 저장소에 들어가지 못했어요. claude.ai/code 에서 GitHub 를 연결하고 이 저장소를 허용한 뒤 다시 해 주세요.",
        "The cloud could not access the GitHub repository. At claude.ai/code, connect GitHub and allow this repository, then try again.",
    ),
    (
        "이 계정에서는 클라우드를 쓸 수 없어요. claude.ai 의 Pro·Max·Team 계정이 필요해요.",
        "The cloud is not available on this account. You need a claude.ai Pro, Max, or Team account.",
    ),
    (
        "claude.ai 계정으로 로그인한 뒤 다시 해 주세요.",
        "Sign in with a claude.ai account, then try again.",
    ),
    (
        "클라우드 대화를 만들지 못했어요. Claude Code 가 아무것도 알려 주지 않았어요.",
        "Could not create the cloud chat. Claude Code did not say why.",
    ),
    (
        "클라우드 대화를 만들지 못했어요. Claude Code 가 알려 준 내용: {detail}",
        "Could not create the cloud chat. Claude Code said: {detail}",
    ),
    ("링크를 열지 못했어요: {e}", "Could not open the link: {e}"),
    ("링크를 만들지 못했어요.", "Could not create the link."),
    ("읽기만 할 수 있어요.", "This is read-only."),
    ("없는 링크예요.", "This link does not exist."),
    (
        "홈 폴더나 디스크 맨 위는 보여 줄 수 없어요. 보여 줄 파일을 폴더 하나에 넣어 그 폴더로 대화를 열어 주세요.",
        "You can't share your home folder or the top of a disk. Put the files in one folder and open a chat in that folder.",
    ),
    (
        "비밀값이 들어 있을 수 있는 폴더라 보여 줄 수 없어요. 보여 줄 파일을 다른 폴더에 넣어 그 폴더로 대화를 열어 주세요.",
        "This folder may hold secrets, so it can't be shared. Put the files in another folder and open a chat in that folder.",
    ),
    (
        "SKILL.md 에 비밀값처럼 보이는 글이 있어서 꾸러미에 넣지 않았어요. 그 글을 지운 뒤 다시 만들어 주세요.",
        "SKILL.md has text that looks like a secret, so it wasn't added to the pack. Remove that text and make the pack again.",
    ),
    (
        "홈 폴더나 디스크 맨 위처럼 넓은 폴더에서는 일할 수 없어요. 일할 파일을 폴더 하나에 넣어 그 폴더를 골라 주세요.",
        "You can't work in a wide folder like your home folder or the top of a disk. Put the files in one folder and choose that folder.",
    ),
    (
        "비밀값이 들어 있을 수 있는 폴더라 대화 폴더로 쓸 수 없어요. 다른 폴더를 골라 주세요.",
        "This folder may hold secrets, so it can't be a chat folder. Choose another folder.",
    ),
    (
        "꺼졌거나 없는 링크예요.",
        "This link is turned off or does not exist.",
    ),
    ("주소를 읽지 못했어요.", "Could not read the address."),
    ("보여 주지 않는 파일이에요.", "This file is not shown."),
    ("없는 파일이에요.", "This file does not exist."),
    (
        "비밀값이 들었을 수 있는 파일이라 보여 주지 않아요.",
        "This file may contain secrets, so it is not shown.",
    ),
    (
        "너무 큰 파일이라 보여 주지 않아요.",
        "This file is too large to show.",
    ),
    ("파일을 읽지 못했어요.", "Could not read the file."),
    ("폴더", "Folder"),
    ("← 위로", "← Up"),
    (
        "개인정보처럼 보이는 기억 {n}개는 보내지 않고 제외했어요.",
        "{n} memory that looks like personal information was removed and will not be sent.\u{1f}{n} memories that look like personal information were removed and will not be sent.",
    ),
    (
        "기억 파일을 읽지 못해 빈 기억으로 시작했어요. 원래 파일은 옆에 보관했어요.",
        "Could not read the memory file, so Calcifer started with an empty memory. The original file was kept next to it.",
    ),
    (
        "기억 파일을 읽지 못했어요.",
        "Could not read the memory file.",
    ),
    (
        "변경을 시작할지 확인해 주세요.",
        "Please confirm whether to start the change.",
    ),
    (
        "요청이 실패했어요. 열어서 이유를 확인해 주세요.",
        "The request failed. Open it to see why.",
    ),
    ("답이 왔어요.", "An answer is ready."),
    (
        "{from} 사용량을 다 써서 {ai} 가 이어받았어요.",
        "{from} ran out of usage, so {ai} took over.",
    ),
    (
        "{from} 사용량을 다 써서 멈췄어요. {ai} 로 넘기지 못했어요.",
        "{from} ran out of usage and work stopped. Couldn't hand it over to {ai}.",
    ),
    (
        "{from} 사용량을 다 써서 멈췄어요. 열어서 어떻게 이을지 골라 주세요.",
        "{from} ran out of usage and work stopped. Open it to choose how to continue.",
    ),
    (
        "이어받은 {ai} 도 사용량을 다 써서 멈췄어요.",
        "{ai} took over but ran out of usage too.",
    ),
    (
        "{ai} 가 이어받았지만 끝내지 못했어요. 열어서 이유를 확인해 주세요.",
        "{ai} took over but couldn't finish. Open it to see why.",
    ),
    (
        "{ai} 사용량을 다 써서 여기서 멈췄어요.",
        "{ai} ran out of usage, so work stopped here.",
    ),
    (
        "안드로이드 에뮬레이터 ({model})",
        "Android emulator ({model})",
    ),
    ("안드로이드 폰 ({model})", "Android phone ({model})"),
    ("iOS 시뮬레이터 ({name})", "iOS simulator ({name})"),
    (
        "기기 이름이 올바르지 않아요.",
        "The device name is not valid.",
    ),
    (
        "adb 를 찾지 못했어요. 안드로이드 스튜디오를 설치해 주세요.",
        "Could not find adb. Please install Android Studio.",
    ),
    ("모르는 기기예요.", "Unknown device."),
    (
        "화면을 받지 못했어요. 기기가 켜져 있는지 확인해 주세요.",
        "Could not get the screen. Check that the device is turned on.",
    ),
    (
        "대화 폴더를 찾지 못했어요.",
        "Could not find the chat folder.",
    ),
    ("그 파일을 찾지 못했어요.", "Could not find that file."),
    (
        "이 대화 폴더 안의 파일만 미리 볼 수 있어요.",
        "Only files inside this chat folder can be previewed.",
    ),
    (
        "홈 폴더나 디스크 맨 위에 바로 있는 파일은 미리 볼 수 없어요. 파일을 폴더 하나에 넣어 주세요.",
        "Files placed directly in your home folder or at the top of a disk cannot be previewed. Put the file in a folder first.",
    ),
    (
        "이 파일은 미리 볼 수 없어요.",
        "This file cannot be previewed.",
    ),
    (
        "미리보기를 준비하지 못했어요: {e}",
        "Could not prepare the preview: {e}",
    ),
    (
        "빌드한 화면을 보여 줘요. 수정한 뒤에는 AI 에게 다시 빌드를 부탁해야 화면이 바뀌어요.",
        "This shows the built version. After changes, ask the AI to build again to update the screen.",
    ),
    (
        "아직 빌드하지 않은 웹앱이라 화면이 비어 보일 수 있어요. AI 에게 '설치하고 빌드해 줘'라고 부탁하면 빌드한 화면을 보여 드려요.",
        "This web app has not been built yet, so the screen may look empty. Ask the AI to 'install and build it' and the built version will be shown.",
    ),
    (
        "아직 빌드하지 않은 웹앱이라 화면이 비어 보일 수 있어요. 이 컴퓨터에서는 앱 안에서 빌드할 수 없어요.",
        "This web app has not been built yet, so the screen may look empty. Building inside the app is not available on this computer.",
    ),
    (
        "미리보기에서 고른 부분을 수정해 줘.",
        "Please change the part I picked in the preview.",
    ),
    ("- 페이지: {page}\n", "- Page: {page}\n"),
    (" (위치: {sel})", " (location: {sel})"),
    ("- 고른 부분: {what}{place}\n", "- Picked: {what}{place}\n"),
    (
        "- 고른 부분: {what} \"{text}\"{place}\n",
        "- Picked: {what} \"{text}\"{place}\n",
    ),
    ("- 바꿀 것: {change}", "- What to change: {change}"),
    ("제목", "Heading"),
    ("문단", "Paragraph"),
    ("버튼", "Button"),
    ("링크", "Link"),
    ("그림", "Image"),
    ("영상", "Video"),
    ("입력칸", "Input field"),
    ("목록 항목", "List item"),
    ("목록", "List"),
    ("메뉴", "Menu"),
    ("머리 부분", "Header"),
    ("아래 부분", "Footer"),
    ("표", "Table"),
    ("입력 양식", "Form"),
    ("글자", "Text"),
    ("부분", "Part"),
    ("첫 화면", "Home page"),
    (
        "이 폴더에서 그 파일을 찾지 못했어요.",
        "Could not find that file in this folder.",
    ),
    ("그 폴더를 찾지 못했어요.", "Could not find that folder."),
    ("폴더만 붙일 수 있어요.", "Only folders can be linked."),
    (
        "컴퓨터 전체나 홈 폴더는 붙일 수 없어요. 일할 폴더를 골라 주세요.",
        "The whole computer or your home folder cannot be linked. Choose a folder to work in.",
    ),
    (
        "이 대화의 폴더예요. 다른 폴더를 골라 주세요.",
        "This is the folder of this chat. Choose a different folder.",
    ),
    ("이미 붙인 폴더예요.", "This folder is already linked."),
    (
        "'{name}' 과 이름이 같은 폴더가 이미 있어요. 폴더 이름으로 일을 나눠서, 이름이 다른 폴더만 붙일 수 있어요.",
        "A folder named '{name}' is already linked. Work is split by folder name, so only folders with different names can be linked.",
    ),
    (
        "폴더는 {MAX_LINKED}개까지 붙일 수 있어요.",
        "You can link up to {MAX_LINKED} folders.",
    ),
    (
        "명령은 한 줄로 적어 주세요. 여러 개면 && 로 이어 주세요.",
        "Write the command on one line. To run several, join them with &&.",
    ),
    (
        "명령은 {COMMAND_CHARS}자까지 적을 수 있어요.",
        "A command can be up to {COMMAND_CHARS} characters.",
    ),
    (
        "비밀 값처럼 보이는 글이 있어요. 명령에 열쇠·비밀번호를 적지 말아 주세요.",
        "This looks like it contains a secret. Do not put keys or passwords in a command.",
    ),
    (
        "버튼은 {MAX_BUTTONS}개까지 둘 수 있어요.",
        "You can have up to {MAX_BUTTONS} buttons.",
    ),
    ("준비하기(설치)", "Set up (install)"),
    ("미리 띄워 보기(개발 서버)", "Preview it (dev server)"),
    ("시작하기", "Start"),
    ("완성본 만들기(빌드)", "Make the final version (build)"),
    ("시험 돌리기", "Run tests"),
    ("검사하기", "Check"),
    ("완성본 미리 보기", "Preview the final version"),
    ("준비하기(파이썬 설치)", "Set up (install Python packages)"),
    ("돌릴 명령을 적어 주세요.", "Write a command to run."),
    (
        "명령은 한 줄, {COMMAND_CHARS}자까지 돌릴 수 있어요.",
        "A command must be one line, up to {COMMAND_CHARS} characters.",
    ),
    (
        "폴더를 찾지 못했어요. 옮기거나 지웠을 수 있어요.",
        "Could not find the folder. It may have been moved or deleted.",
    ),
    (
        "이 폴더에서 다른 명령이 돌고 있어요. 먼저 멈춰 주세요.",
        "Another command is running in this folder. Stop it first.",
    ),
    (
        "명령을 띄우지 못했어요: {e}",
        "Could not start the command: {e}",
    ),
    ("매일 오전 {h}:{m}", "Every day at {h}:{m} AM"),
    ("매일 오후 {h}:{m}", "Every day at {h}:{m} PM"),
    ("평일 오전 {h}:{m}", "Weekdays at {h}:{m} AM"),
    ("평일 오후 {h}:{m}", "Weekdays at {h}:{m} PM"),
    ("월요일", "Monday"),
    ("화요일", "Tuesday"),
    ("수요일", "Wednesday"),
    ("목요일", "Thursday"),
    ("금요일", "Friday"),
    ("토요일", "Saturday"),
    ("일요일", "Sunday"),
    ("매주 {day} 오후 {h}:{m}", "Every {day} at {h}:{m} PM"),
    ("매주 {day} 오전 {h}:{m}", "Every {day} at {h}:{m} AM"),
    ("돌릴 요청을 적어 주세요.", "Write a request to run."),
    (
        "요청은 {TEXT_CHARS}자까지 적을 수 있어요.",
        "A request can be up to {TEXT_CHARS} characters.",
    ),
    ("시간을 다시 골라 주세요.", "Please choose the time again."),
    (
        "예약을 저장하지 못했어요. 다시 눌러 주세요.",
        "Could not save the schedule. Please try again.",
    ),
    (
        "대화 하나에 예약은 {MAX_PER_CHAT}개까지 둘 수 있어요.",
        "A chat can have up to {MAX_PER_CHAT} schedules.",
    ),
    (
        "스킬 폴더 이름에 쓸 수 없는 글자가 있어요.",
        "A skill folder name has characters that are not allowed.",
    ),
    (
        "'{name}' 에 SKILL.md 가 없어요.",
        "'{name}' has no SKILL.md.",
    ),
    (
        "'{name}' 파일을 읽지 못했어요: {e}",
        "Could not read a file in '{name}': {e}",
    ),
    (
        "스킬 폴더를 읽지 못했어요: {e}",
        "Could not read the skill folder: {e}",
    ),
    (
        "스킬 하나에 파일이 {MAX_SKILL_FILES}개보다 많아요.",
        "A skill has more than {MAX_SKILL_FILES} files.",
    ),
    (
        "이 꾸러미는 열 수 없어요: {m}",
        "This pack cannot be opened: {m}",
    ),
    ("zip 파일이 아니에요", "it is not a zip file"),
    ("항목이 너무 많아요", "it has too many items"),
    ("항목을 읽지 못했어요", "an item could not be read"),
    ("링크가 들어 있어요", "it contains links"),
    (
        "폴더 밖을 가리키는 이름이 있어요",
        "a name points outside the folder",
    ),
    ("너무 큰 파일이 있어요", "it has a file that is too large"),
    ("꾸러미가 너무 커요", "the pack is too large"),
    ("이상한 이름이 있어요", "it has an odd file name"),
    ("꾸러미 표시가 깨졌어요", "the pack marker is broken"),
    (
        "Calcifer 꾸러미가 아니거나 새 판이에요",
        "it is not a Calcifer pack, or it is a newer version",
    ),
    ("지침이 깨졌어요", "the instructions are broken"),
    ("연결 설정이 깨졌어요", "the connection settings are broken"),
    ("숨김 파일이 있어요", "it has hidden files"),
    ("모르는 항목 '{name}'", "unknown item '{name}'"),
    (
        "Calcifer 꾸러미 표시가 없어요",
        "it has no Calcifer pack marker",
    ),
    (
        "'{name}' 스킬에 SKILL.md 가 없어요",
        "the '{name}' skill has no SKILL.md",
    ),
    ("이름이 비었어요", "a name is empty"),
    (
        "'{name}' 스킬을 쓰지 못했어요: {e}",
        "Could not write the '{name}' skill: {e}",
    ),
    (
        "메신저 연결을 저장하지 못했어요: {e}",
        "Could not save the messenger connection: {e}",
    ),
    (
        "\n\n…(나머지는 Calcifer 에서 봐 주세요)",
        "\n\n…(see the rest in Calcifer)",
    ),
    (
        "봇 토큰 꼴이 맞지 않아요.",
        "The bot token doesn't look right.",
    ),
    (
        "봇 토큰이 맞지 않아요. BotFather 가 준 토큰을 다시 붙여 넣어 주세요.",
        "The bot token isn't valid. Paste the token from BotFather again.",
    ),
    (
        "메신저 서버가 거절했어요({code}): {why}",
        "The messenger server refused ({code}): {why}",
    ),
    (
        "메신저 서버에 닿지 못했어요: {e}",
        "Could not reach the messenger server: {e}",
    ),
    (
        "메신저 서버가 거절했어요: {why}",
        "The messenger server refused: {why}",
    ),
    (
        "Calcifer 와 연결됐어요. 맡길 일을 글로 보내 주세요. 답은 읽기만 해서 드리고, 파일은 바꾸지 않아요.",
        "Connected to Calcifer. Send me a task as a message. I'll only read files to answer and won't change them.",
    ),
    (
        "맡길 일을 글로 보내 주세요. 정해 둔 폴더에서 새 대화로 시작하고, 끝나면 답을 여기로 보내 드려요. 파일을 바꾸는 일은 컴퓨터에서 이어서 해 주세요.",
        "Send a task as a message. It starts as a new conversation in the chosen folder, and the answer comes back here when done. Continue on your computer for anything that changes files.",
    ),
    (
        "받았어요. 끝나면 답을 보내 드릴게요.",
        "Got it. I'll send the answer when it's done.",
    ),
    (
        "Calcifer 설정 › 모바일 연동 › 메신저에서 일할 폴더를 먼저 골라 주세요.",
        "First choose a working folder in Calcifer Settings › Mobile › Messenger.",
    ),
    (
        "맡길 폴더를 확인하지 못했어요. Calcifer 설정 › 모바일 연동 › 메신저에서 일할 폴더를 다시 골라 주세요.",
        "Couldn't confirm the working folder. Choose it again in Calcifer Settings › Mobile › Messenger.",
    ),
    (
        "대화를 만들지 못했어요: {e}",
        "Could not start a conversation: {e}",
    ),
    (
        "요청을 보내지 못했어요: {e}",
        "Could not send the request: {e}",
    ),
    (
        "일을 마치지 못했어요: {body}",
        "Couldn't finish the task: {body}",
    ),
    (
        "작업이 끝났어요. 자세한 것은 Calcifer 에서 봐 주세요.",
        "Done. See the details in Calcifer.",
    ),
    (
        "봇 토큰 꼴이 맞지 않아요. BotFather 가 준 '숫자:글자' 꼴 전체를 붙여 넣어 주세요.",
        "The bot token doesn't look right. Paste the whole 'number:letters' token from BotFather.",
    ),
    ("먼저 봇을 연결해 주세요.", "Connect a bot first."),
    (
        "메신저 서버가 알려 준 봇 이름이 이상해요.",
        "The bot name from the messenger server looks wrong.",
    ),
    (
        "Codex 버전을 확인하지 못해서 시작하지 않았어요. 잠시 뒤 다시 보내 보고, 계속되면 Codex 를 다시 설치해 주세요.",
        "Calcifer didn't start because it couldn't check the Codex version. Try sending again shortly. If it keeps happening, reinstall Codex.",
    ),
    (
        "지난번에 변경을 되돌리다 멈춰서 일부 파일을 제자리에 돌려놓지 못했어요. 파일은 아래에 남겨 뒀어요. 꺼내거나 지우면 더 알리지 않아요.\n{place}",
        "Undoing changes was interrupted last time, and some files couldn't be put back. They are kept here. Take them out or delete them to stop this message.\n{place}",
    ),
    (
        "Gemini CLI 버전을 확인하지 못해서 시작하지 않았어요. 잠시 뒤 다시 보내 보고, 계속되면 Gemini CLI 를 다시 설치해 주세요.",
        "Calcifer didn't start because it couldn't check the Gemini CLI version. Try sending again shortly. If it keeps happening, reinstall Gemini CLI.",
    ),
    (
        "이 Gemini CLI 버전은 대화 기록을 따로 남겨서 시작하지 않았어요. Gemini CLI 를 최신 버전으로 업데이트한 뒤 다시 보내 주세요.",
        "Calcifer didn't start because this Gemini CLI version keeps its own chat history. Update Gemini CLI to the latest version, then send again.",
    ),
    (
        "기록을 남기지 않게 준비하지 못해서 시작하지 않았어요. 다시 보내 주세요. ({e})",
        "Calcifer didn't start because it couldn't set up this chat to leave no history. Send it again. ({e})",
    ),
    (
        "이 Codex 버전에서는 비밀 폴더 읽기를 막을 수 없어서 시작하지 않았어요. Codex 를 최신 버전으로 업데이트한 뒤 다시 보내 주세요.",
        "Calcifer didn't start because this Codex version can't block reading private folders. Update Codex to the latest version, then send again.",
    ),
    (
        "Codex 는 폴더 밖 파일도 읽을 수 있어서 메신저로 맡긴 일에는 쓰지 않아요. Calcifer 에서 AI 서비스를 Claude Code 나 Gemini CLI 로 바꿔 주세요.",
        "Codex can read files outside the folder, so it isn't used for tasks sent by messenger. Switch the AI service to Claude Code or Gemini CLI in Calcifer.",
    ),
    (
        "앞서 맡긴 일 {n}개가 아직 진행 중이에요. 끝나면 다시 보내 주세요.",
        "{n} earlier tasks are still running. Send again when they finish.",
    ),
    (
        "홈 폴더나 디스크 맨 위는 고를 수 없어요. 일할 폴더 하나를 골라 주세요.",
        "You can't choose your home folder or the top of a disk. Choose one working folder.",
    ),
    ("다른 사람", "Someone else"),
    (
        "{who} 님이 이 폴더를 바꾸는 중이라 기다려요",
        "Waiting while {who} changes this folder",
    ),
    (
        "팀원 표시가 이상해요. 나누기를 다시 켜 주세요.",
        "Your sharing ID looks wrong. Turn sharing on again.",
    ),
    (
        "함께 쓰는 폴더에 쓰지 못했어요: {e}",
        "Couldn't write to the shared folder: {e}",
    ),
    (
        "다른 사람에게 보일 이름을 적어 주세요.",
        "Enter the name others will see.",
    ),
    (
        "이 대화의 폴더를 찾지 못했어요.",
        "Couldn't find this chat's folder.",
    ),
    (
        "함께 쓰는 폴더에 '바꾸는 중' 표시를 남기지 못했어요. 이번 변경은 다른 사람의 변경과 겹칠 수 있어요.",
        "Couldn't leave a 'changing' mark in the shared folder. This change may overlap with someone else's.",
    ),
    (
        "함께 쓰는 폴더라 바꾸기 전 사본을 다시 만들려 했는데 실패했어요. 되돌릴 수 없어서 파일을 바꾸지 않았어요. 다시 보내 주세요.",
        "This is a shared folder, so a fresh copy was needed before changing, but making it failed. Files were left unchanged because the change couldn't be undone. Please send again.",
    ),
    (
        "함께 쓰는 폴더의 '.calcifer-team' 이 다른 곳으로 이어져 있어 쓰지 않았어요.",
        "'.calcifer-team' in the shared folder points somewhere else, so nothing was written.",
    ),
    (
        "앱 이름을 적어 주세요. 예: 메모",
        "Enter an app name. e.g. Notes",
    ),
    (
        "앱을 설치된 앱 목록에서 골라 주세요.",
        "Pick the app from the installed apps list.",
    ),
    (
        "앱 조작 도우미(Calcifer Desktop)를 띄우지 못했어요.",
        "Couldn't start the app control helper (Calcifer Desktop).",
    ),
    (
        "앱 조작 도우미의 서명을 확인하지 못했어요.",
        "Couldn't verify the app control helper's signature.",
    ),
    (
        "앱 조작 도우미는 Calcifer 앱 안에서만 돌아요.",
        "The app control helper runs only inside the Calcifer app.",
    ),
    (
        "앱 조작 도우미는 Calcifer 가 띄울 때만 돌아요.",
        "The app control helper runs only when Calcifer starts it.",
    ),
    (
        "앱 조작 도우미가 아닌 프로그램이 응답해서 연결하지 않았어요.",
        "Another program answered instead of the app control helper, so it wasn't connected.",
    ),
    (
        "앱 조작 도우미가 연결을 받지 않았어요. 잠시 뒤 다시 해 주세요.",
        "The app control helper didn't accept the connection. Please try again in a moment.",
    ),
    (
        "앱 조작 도우미가 확인 단계를 받지 않았어요.",
        "The app control helper didn't accept the confirmed step.",
    ),
    (
        "계획을 확인받은 단계에서만 누르거나 입력할 수 있어요. 이 앱에서 할 일을 계획에 적어 확인을 받아 주세요.",
        "You can press or type only in a step whose plan the user confirmed. Put what you will do in this app into the plan and get it confirmed.",
    ),
    (
        "사용자 임시 폴더를 찾지 못했어요.",
        "Couldn't find the user's temporary folder.",
    ),
    (
        "'{app}' 은 사용자가 계획을 확인한 뒤에만 볼 수 있어요. 이 앱에서 할 일을 계획에 적어 확인을 받아 주세요.",
        "'{app}' can be viewed only after the user confirms the plan. Put what you will do in this app into the plan and get it confirmed.",
    ),
    (
        "'{name}' 은 명령 실행·다른 앱 조작처럼 허용 범위를 넘을 수 있는 앱이라 허용할 수 없어요.",
        "'{name}' can go beyond what you allow, like running commands or controlling other apps, so it can't be allowed.",
    ),
    (
        "'{app}' 은 허용한 앱이 아니에요. Calcifer 설정 › 웹·앱 쓰기 › 컴퓨터 앱 대신 조작에서 허용한 앱만 조작할 수 있어요.",
        "'{app}' is not an allowed app. Only apps allowed in Calcifer Settings › Web & apps › Use apps for me can be controlled.",
    ),
    (
        "'{app}' 이 켜져 있지 않아요. 앱을 먼저 열어 달라고 사용자에게 말해 주세요.",
        "'{app}' is not running. Ask the user to open the app first.",
    ),
    (
        "그 번호의 요소가 없어요. desktop_look 으로 먼저 살펴 주세요.",
        "No element with that number. Use desktop_look first.",
    ),
    (
        "입력할 글은 1~2000자여야 해요.",
        "Text to type must be 1 to 2000 characters.",
    ),
    ("누를 수 없는 키예요.", "That key can't be pressed."),
    ("모르는 도구예요.", "Unknown tool."),
    (
        "앱 조작 도우미(Calcifer Desktop)에 손쉬운 사용 권한이 없어 앱을 조작하지 못했어요. 시스템 설정 › 개인정보 보호 및 보안 › 손쉬운 사용에서 Calcifer Desktop 을 켜 달라고 사용자에게 말해 주세요.",
        "The app control helper (Calcifer Desktop) has no Accessibility permission, so the app couldn't be controlled. Ask the user to turn on Calcifer Desktop in System Settings › Privacy & Security › Accessibility.",
    ),
    (
        "화면이 바뀌었어요. desktop_look 으로 다시 살펴 주세요.",
        "The screen changed. Use desktop_look again.",
    ),
    (
        "그 앱을 맨 앞으로 가져오지 못해 입력하지 않았어요.",
        "Couldn't bring that app to the front, so nothing was typed.",
    ),
    (
        "그 앱을 맨 앞으로 가져오지 못해 키를 누르지 않았어요.",
        "Couldn't bring that app to the front, so no key was pressed.",
    ),
    (
        "입력할 글에는 줄바꿈·탭을 넣을 수 없어요. desktop_key 의 enter·tab 을 써 주세요.",
        "Text to type can't contain line breaks or tabs. Use enter or tab with desktop_key.",
    ),
    (
        "그 앱에 열기·저장 창이나 대화 상자가 떠 있어 조작하지 않았어요. 사용자에게 닫아 달라고 말해 주세요.",
        "An open/save panel or dialog is open in that app, so nothing was done. Ask the user to close it.",
    ),
    (
        "입력 중에 다른 앱이 앞으로 나와 멈췄어요. 일부만 입력됐을 수 있어요.",
        "Stopped because another app came to the front while typing. Only part of the text may have been typed.",
    ),
    (
        "그 앱의 창이 너무 크거나 응답이 없어 제때 끝내지 못했어요. 창을 작게 하거나 다른 방법을 써 주세요.",
        "That app's window was too large or didn't respond, so it couldn't finish in time. Make the window smaller or try another way.",
    ),
    (
        "그 앱에 열린 창이 없어요. 사용자에게 창을 열어 달라고 말해 주세요.",
        "That app has no open window. Ask the user to open one.",
    ),
    (
        "앱 조작 도우미(Calcifer Desktop)가 System Events 를 쓰도록 허용되지 않았어요. 시스템 설정 › 개인정보 보호 및 보안 › 자동화에서 Calcifer Desktop 아래 System Events 를 켜 달라고 사용자에게 말해 주세요.",
        "The app control helper (Calcifer Desktop) isn't allowed to use System Events. Ask the user to turn on System Events under Calcifer Desktop in System Settings › Privacy & Security › Automation.",
    ),
];
