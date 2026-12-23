import type { Dict } from "../index.svelte";

export default {
  // 공통 단추
  "닫기": "Close",
  "창 닫기": "Close window",
  "취소": "Cancel",
  "저장": "Save",
  "보내기": "Send",
  "되돌리기": "Undo",
  "가져오기": "Bring in",
  "지우기": "Delete",
  "아니요": "No",
  "만들기": "Create",
  "폴더를 살펴보는 중이에요.": "Looking through the folder.",
  "바뀐 파일을 살펴보는 중이에요.": "Looking at the changed files.",
  "파일이 많아 앞부분만 보여요.": "There are a lot of files, so only the first ones are shown.",
  "설명 없음": "No description",

  // FolderBox
  "{n}줄까지 적을 수 있어요.": ["You can write up to {n} line.", "You can write up to {n} lines."],
  "한 줄에 {n}자까지 적을 수 있어요.": ["Each line can be up to {n} character.", "Each line can be up to {n} characters."],
  "수정한 내용을 저장하지 않고 닫을까요?": "Close without saving your changes?",
  "계속 쓰기": "Keep editing",
  "'{name}' 폴더 지침을 비웠어요.": "Cleared the instructions for the '{name}' folder.",
  "'{name}' 폴더 지침을 저장했어요. 새 요청부터 써요. 없어진 파일 {n}개는 제외했어요.": [
    "Saved the instructions for the '{name}' folder. It applies from your next request. Removed {n} file that no longer exists.",
    "Saved the instructions for the '{name}' folder. It applies from your next request. Removed {n} files that no longer exist.",
  ],
  "'{name}' 폴더 지침을 저장했어요. 새 요청부터 써요.": "Saved the instructions for the '{name}' folder. It applies from your next request.",
  "폴더 지침": "Folder instructions",
  "불러오는 중이에요.": "Loading.",
  "'{name}' 폴더에서 보내는 요청마다 AI 에게 먼저 전해요. 이 컴퓨터에만 저장하고, 새 요청부터 써요.":
    "This is passed to the AI first with every request from the '{name}' folder. It's saved only on this computer and applies from your next request.",
  "하는 일과 원하는 방식": "What you do and how you like it done",
  "자유롭게 적어 주세요.": "Write it however you like.",
  "예: 동네 카페 홍보 자료를 만드는 폴더예요. 손님에게 보내는 글은 존댓말로 써 주세요.":
    "e.g. This folder is for promo materials for a local cafe. Keep messages to customers polite.",
  "{len}/{max}자. 넘친 만큼 줄여 주세요.": "{len}/{max} characters. Please cut the extra.",
  "{len}/{max}자": "{len}/{max} characters",
  "항상 지킬 것": "Always follow",
  "한 줄에 하나씩, {n}줄까지 적어요.": ["One per line, up to {n} line.", "One per line, up to {n} lines."],
  "예: 가격은 원 단위로\n예: 이모지는 쓰지 않기": "e.g. Show prices in won\ne.g. Don't use emoji",
  "{len}/{max}줄. {why}": "{len}/{max} lines. {why}",
  "{len}/{max}줄": "{len}/{max} lines",
  "늘 참고할 파일": "Files to always check",
  "일과 관련 있으면 AI 가 먼저 읽어요. {n}개까지 고를 수 있고, 비밀값이 보이는 파일은 고를 수 없어요.": [
    "The AI reads these first when they relate to the task. You can pick up to {n}, and files with secrets can't be picked.",
    "The AI reads these first when they relate to the task. You can pick up to {n}, and files with secrets can't be picked.",
  ],
  "지금 없어요": "Missing now",
  "{path} 제외": "Remove {path}",
  "제외": "Remove",
  "파일 이름으로 찾기": "Search by file name",
  "'{q}'에 맞는 파일이 없어요.": "No files match '{q}'.",
  "폴더에 고를 파일이 없어요.": "There are no files to pick in this folder.",
  "파일이 많아 앞부분만 보여요. 이름으로 찾아 주세요.": "There are a lot of files, so only the first ones are shown. Search by name.",
  "{n}개를 다 골랐어요. 더 넣으려면 하나를 빼 주세요.": [
    "You've picked all {n}. Remove one to add another.",
    "You've picked all {n}. Remove one to add another.",
  ],
  "다 골랐어요": "Done",
  "＋ 파일 고르기": "＋ Pick files",
  "읽기만 하기": "Read only",
  "AI 가 파일을 바꾸지 않고 답만 해요. AI 가 바꾸자고 해도 Calcifer 가 막아요.":
    "The AI only answers and doesn't change files. If it tries to, Calcifer stops it.",
  "기억 범위": "Memory scope",
  "설정에서 기억이 꺼져 있어서 지금은 쓰지 않아요.": "Memory is turned off in Settings, so this isn't used right now.",
  "모든 폴더 기억 함께 쓰기": "Share memory with all folders",
  "설정 › 기억의 취향을 이 폴더에도 함께 써요.": "Your preferences in Settings › Memory also apply to this folder.",
  "이 폴더 기억만 따로": "Keep this folder's memory separate",
  "설정 › 기억의 공통 취향은 붙이지 않고, 이 폴더에서 배운 것만 써요.":
    "Leaves out the shared preferences in Settings › Memory and uses only what was learned in this folder.",
  "AI 에게 이렇게 전해요": "What the AI will see",
  "적은 것이 없어서 아무것도 붙이지 않아요.": "Nothing is written yet, so nothing is added.",

  // PackBox
  "꾸러미를 저장했어요: {path}": "Saved the pack: {path}",
  "스킬 {names}": "Skill {names}",
  "연결 {names}": "Connection {names}",
  "추가했어요: {list}": "Added: {list}",
  "추가한 것이 없어요.": "Nothing was added.",
  "(같은 이름이 있어 건너뜀: {names})": "(Skipped because the name already exists: {names})",
  "연결은 설정 › 도구 연결에서 내 열쇠를 채워 주세요.": "For connections, fill in your own keys in Settings › Connected tools.",
  "팀 꾸러미": "Team pack",
  "받은 꾸러미 열기": "Open a pack you received",
  "팀원에게 줄 zip 하나로 묶어요. 연결의 열쇠 값은 담지 않아요.":
    "Bundles everything into one zip for your teammates. Connection keys aren't included.",
  "살펴보는 중이에요.": "Taking a look.",
  "이 폴더 지침(지침·항상 지킬 것·읽기만)": "This folder's instructions (instructions, always follow, read only)",
  "스킬": ["Skill", "Skills"],
  "켜 둔 스킬이 없어요.": "No skills are turned on.",
  "연결": "Connections",
  "연결이 없어요.": "No connections.",
  "zip 으로 저장": "Save as zip",
  "팀원에게 받은 꾸러미(zip)를 열어요. 무엇이 들었는지 먼저 보여 드리고, 고른 것만 추가해요.":
    "Open a pack (zip) from a teammate. You'll see what's inside first, and only what you pick gets added.",
  "꾸러미 고르기": "Choose a pack",
  "이 대화 폴더 지침에 추가해요.": "Adds to this chat's folder instructions.",
  "대화를 열고 받아야 추가할 수 있어요.": "Open a chat first to add this.",
  "(읽기만)": "(Read only)",
  "{desc} (파일 {n}개)": ["{desc} ({n} file)", "{desc} ({n} files)"],
  "SKILL.md 보기": "View SKILL.md",
  "열쇠는 비어 있어요. 추가한 뒤 내 열쇠를 채워야 켜져요.": "Keys are empty. Fill in your own keys after adding to turn them on.",
  "빈 꾸러미예요.": "This pack is empty.",
  "고른 것 추가": "Add selected",

  // ScheduleBox
  "월요일": "Monday",
  "화요일": "Tuesday",
  "수요일": "Wednesday",
  "목요일": "Thursday",
  "금요일": "Friday",
  "토요일": "Saturday",
  "일요일": "Sunday",
  "매일": "Every day",
  "평일(월~금)": "Weekdays (Mon–Fri)",
  "매주": "Every week",
  "다음: {month}월 {day}일 {hour}:{min}": "Next: {month}/{day} {hour}:{min}",
  "예약을 수정했어요.": "Schedule updated.",
  "예약을 두었어요.": "Schedule set.",
  "정해진 시간마다 돌리기": "Run on a schedule",
  "차례가 되면 이 대화에 같은 요청을 보내고, 끝나면 알려 드려요. 자동으로 도는 요청은 읽기만 해서 파일을 바꾸지 않아요.":
    "When it's time, the same request is sent to this chat and you'll be told when it's done. Scheduled requests only read, so they don't change files.",
  "Calcifer 가 켜져 있을 때만 돌아요. 창을 닫아도 돌게 하려면 설정 › 일반 › '창을 닫으면'을 '늘 남기'로 두세요.":
    "It runs only while Calcifer is open. To keep it running after you close the window, set 'When you close the window' to 'Always stay' in Settings › General.",
  "{when} 예약 켜기": "Turn on schedule for {when}",
  "수정": "Edit",
  "예: 받은편지함에서 오늘 온 메일을 요약해 줘": "e.g. Summarize today's emails in my inbox",
  "돌릴 요청": "Request to run",
  "반복": "Repeat",
  "요일": "Day",
  "시각": "Time",
  "새로 두기": "New schedule",
  "수정한 대로 두기": "Save changes",
  "예약 두기": "Set schedule",

  // MergeBox
  "새 파일": "New file",
  "수정한 파일": "Edited file",
  "지운 파일": "Deleted file",
  "{n}개 넣음": ["{n} added", "{n} added"],
  "{n}개 지움": ["{n} deleted", "{n} deleted"],
  "{n}개 건너뜀": ["{n} skipped", "{n} skipped"],
  "원래 폴더 '{name}'에 {parts}. 덮어쓴 원래 파일은 작업 공간에 보관해 두었어요.":
    "In the original folder '{name}': {parts}. The original files that were overwritten are kept in the workspace.",
  "원래 폴더 '{name}'에 바뀐 것 없음. 덮어쓴 원래 파일은 작업 공간에 보관해 두었어요.":
    "Nothing changed in the original folder '{name}'. The original files that were overwritten are kept in the workspace.",
  "작업 공간과 그 대화를 지웠어요. 원래 폴더는 그대로예요.": "Deleted the workspace and its chat. The original folder is unchanged.",
  "원래 폴더에 넣기": "Add to original folder",
  "바뀐 파일을 살펴보는 중이에요…": "Looking at the changed files…",
  "이 작업 공간에서 바뀐 파일이 없어요. 원래 폴더 '{name}'와 같아요.":
    "No files changed in this workspace. It's the same as the original folder '{name}'.",
  "이 안에서 바뀐 파일 {n}개를 원래 폴더 '{name}'에 넣어요. 덮어쓰거나 지울 원래 파일은 먼저 보관해 둬요.": [
    "Puts the {n} file changed in this version into the original folder '{name}'. Original files that get overwritten or deleted are kept first.",
    "Puts the {n} files changed in this version into the original folder '{name}'. Original files that get overwritten or deleted are kept first.",
  ],
  "겹친 파일 {n}개": ["{n} overlapping file", "{n} overlapping files"],
  "작업 공간을 만든 뒤 원래 폴더에서도 바뀐 파일이에요. 이 안의 것으로 넣을 파일만 골라 주세요. 고르지 않으면 원래 폴더 것을 둬요.":
    "These files also changed in the original folder after the workspace was made. Pick the ones to replace with this version. Unpicked files keep the original folder's copy.",
  "그대로 넣을 파일 {n}개": ["{n} file to put in as is", "{n} files to put in as is"],
  "이 안의 대화와 사본을 지울까요? 원래 폴더는 그대로예요.": "Delete this version's chat and copy? The original folder stays as is.",
  "이 안 버리기": "Discard this version",

  // CloudBox
  "클라우드로 넘겼어요. 진행은 claude.ai 에서 볼 수 있어요.": "Moved to the cloud. You can follow along on claude.ai.",
  "클라우드로 넘기기": "Move to cloud",
  "준비가 됐는지 살펴보는 중이에요.": "Checking if everything's ready.",
  "이 폴더의 일을 Claude Code 클라우드로 넘겨요. 맥을 덮어도 클라우드에서 계속하고, 진행은 claude.ai 에서 볼 수 있어요.":
    "Moves this folder's work to Claude Code in the cloud. It keeps going even if you close your Mac, and you can follow along on claude.ai.",
  "클라우드는 GitHub 에 올린 '{branch}' 브랜치에서 시작해요. 끝나면 GitHub 에 새 브랜치로 올려요.":
    "The cloud starts from the '{branch}' branch on GitHub. When it's done, it pushes a new branch to GitHub.",
  "클라우드에서 할 일": "What to do in the cloud",
  "예: 메뉴판에 가격을 넣고 모바일에서도 보기 좋게 바꿔 줘": "e.g. Add prices to the menu and make it look good on mobile",
  "넘기는 중": "Moving",
  "넘기기 전에 해 주셔야 하는 것 {n}개": [
    "{n} thing to do before moving",
    "{n} things to do before moving",
  ],
  "확인 중": "Checking",
  "다시 확인": "Check again",
  "넘긴 일": "Moved work",
  "{ago} ('{branch}' 브랜치에서)": "{ago} (from the '{branch}' branch)",
  "클라우드에서 보기": "View in the cloud",
  "결과 가져오기": "Get the results",
  "클라우드가 GitHub 에 올린 브랜치를 받아 그 브랜치로 옮겨요. 지금 브랜치는 그대로 남아요.":
    "Gets the branch the cloud pushed to GitHub and switches to it. Your current branch stays as is.",
  "지금 브랜치": "Current branch",
  "이 브랜치로 옮기기": "Switch to this branch",
  "클라우드가 올린 브랜치가 아직 없어요. 클라우드에서 일이 끝나면 다시 가져와 주세요.":
    "The cloud hasn't pushed a branch yet. Try again once the work in the cloud is done.",
  "받는 중": "Getting",
  "다시 가져오기": "Get again",

  // LanBox
  "와이파이 링크를 껐어요.": "Turned off the Wi-Fi link.",
  "같은 와이파이로 보여 주기": "Show on same Wi-Fi",
  "같은 와이파이의 휴대폰이나 다른 컴퓨터 브라우저에서 이 주소를 열어 주세요. 읽기만 돼요.":
    "Open this address in a browser on a phone or another computer on the same Wi-Fi. It's read only.",
  "링크를 아는 사람은 같은 와이파이에서 볼 수 있어요. 다 보셨으면 꺼 주세요. 앱을 끄면 함께 꺼져요.":
    "Anyone with the link on the same Wi-Fi can see it. Turn it off when you're done. It also turns off when you quit the app.",
  "링크를 복사했어요.": "Link copied.",
  "링크 복사": "Copy link",
  "끄기": "Turn off",
  "이 폴더의 파일 {n}개를 같은 와이파이의 휴대폰·컴퓨터에서 링크로 볼 수 있어요. 읽기만 되고, 켠 동안에만 열려요.": [
    "{n} file in this folder can be viewed by link from a phone or computer on the same Wi-Fi. It's read only and open only while it's on.",
    "{n} files in this folder can be viewed by link from a phone or computer on the same Wi-Fi. It's read only and open only while it's on.",
  ],
  "index.html 이 있어서 링크를 열면 그 페이지가 바로 떠요. 만든 앱을 휴대폰에서 써 볼 수 있어요.":
    "There's an index.html, so opening the link shows that page right away. You can try your app on your phone.",
  "비밀값이 들어 있을 것 같은 파일 {n}개는 보여 주지 않아요.": [
    "{n} file that may contain secrets won't be shown.",
    "{n} files that may contain secrets won't be shown.",
  ],
  "링크를 아는 사람은 같은 와이파이에서 볼 수 있어요. 카페 같은 공용 와이파이에서는 켜지 마세요.":
    "Anyone with the link on the same Wi-Fi can see it. Don't turn it on with public Wi-Fi, like at a cafe.",
  "켜는 중": "Turning on",
  "링크 켜기": "Turn on link",

  // RevertBox
  "바뀐 파일": "Changed file",
  "변경 되돌리기": "Undo changes",
  "되돌릴 변경이 없어요.": "There are no changes to undo.",
  "되돌릴 파일을 골라 주세요. 지금 내용은 지우지 않고 따로 보관해요.":
    "Pick the files to undo. The current content isn't deleted; it's kept aside.",
  "{path} 바뀐 내용 접기": "Hide changes in {path}",
  "{path} 바뀐 내용 보기": "Show changes in {path}",
  "접기": "Hide",
  "바뀐 내용": "Changes",
  "모두 되돌리기": "Undo all",
  "고른 {n}개 되돌리기": ["Undo {n} selected", "Undo {n} selected"],

  // ImportBox
  "{y}년 {m}월 {d}일": "{m}/{d}/{y}",
  "가져왔어요. 이어서 물어보면 지난 대화를 바탕으로 답해요.": "Brought it in. Ask a follow-up and the answer will build on the earlier chat.",
  "쓰던 도구의 대화 가져오기": "Bring in chats from other tools",
  "이 폴더에서 Claude Code·Codex 로 나눈 대화를 새 대화로 가져와요. 주고받은 글만 가져오고, 도구 실행 기록은 빼요. 원래 기록은 그대로 둬요.":
    "Brings chats you had in this folder with Claude Code or Codex into a new chat. Only the messages come over, not the tool run logs. The original history stays as is.",
  "이 컴퓨터의 기록을 찾는 중이에요…": "Looking for history on this computer…",
  "이 폴더에서 쓰던 대화를 찾지 못했어요. 다른 폴더에서 썼다면 그 폴더의 대화에서 열어 주세요.":
    "Couldn't find any chats from this folder. If you used another folder, open this from a chat in that folder.",
  "(제목 없음)": "(Untitled)",
  "{tool} ({day}, 요청 {n}개)": ["{tool} ({day}, {n} request)", "{tool} ({day}, {n} requests)"],
  "가져오는 중…": "Bringing in…",

  // ResendBox
  "다시 보내기 전에": "Before sending again",
  "이 요청 뒤에 파일을 바꿨어요. 다시 보내도 파일은 지금 그대로예요.":
    "Files were changed after this request. Sending again leaves the files as they are now.",
  "이 요청 뒤에 파일을 {n}번 바꿨어요. 다시 보내도 파일은 지금 그대로예요.": [
    "Files were changed {n} time after this request. Sending again leaves the files as they are now.",
    "Files were changed {n} times after this request. Sending again leaves the files as they are now.",
  ],
  "가장 최근에 바뀐 파일: {files} 외 {n}개": ["Most recently changed: {files} and {n} more", "Most recently changed: {files} and {n} more"],
  "가장 최근에 바뀐 파일: {files}": "Most recently changed: {files}",
  "되돌리기는 가장 최근 변경만 돼서, 이 요청 앞 상태로는 돌릴 수 없어요.":
    "Undo only works on the latest change, so you can't go back to before this request.",
  "파일 되돌리고 보내기": "Undo files and send",
  "파일은 두고 보내기": "Keep files and send",

  // RevertToBox
  "이 변경 전으로 되돌리기": "Go back to before this change",
  "이 변경과 그 뒤 변경까지 {n}개를 모두 되돌려요.": [
    "Undoes this change and the ones after it, {n} in all.",
    "Undoes this change and the ones after it, {n} in all.",
  ],
  "이 변경을 되돌려요.": "Undoes this change.",
  "지금 내용은 지우지 않고 따로 보관해요.": "The current content isn't deleted; it's kept aside.",
  "그때와 지금 파일이 같아서 바뀌는 파일은 없어요.": "The files are the same as back then, so nothing will change.",
  "그때 내용으로 돌아가는 파일 ({n}개)": ["Files going back to how they were ({n})", "Files going back to how they were ({n})"],
  "그 뒤에 생겨 치워 둘 파일 ({n}개)": ["Files added later that will be set aside ({n})", "Files added later that will be set aside ({n})"],

  // BranchBox
  "안 {n}개를 따로 된 공간에서 만들기 시작했어요. 끝나면 마음에 드는 안을 원래 폴더에 넣어 주세요.": [
    "Started making {n} version in separate spaces. When they're done, put the one you like into the original folder.",
    "Started making {n} versions in separate spaces. When they're done, put the one you like into the original folder.",
  ],
  "여러 안 받기": "Get several versions",
  "같은 요청을 폴더 사본 여러 개에서 동시에 맡겨요. 원래 폴더는 그대로 두고, 안마다 대화가 따로 열려요. 비교해 보고 마음에 드는 안만 원래 폴더에 넣으면 돼요.":
    "Runs the same request in several copies of the folder at once. The original folder stays as is, and each version opens in its own chat. Compare them and put only the one you like into the original folder.",
  "폴더를 안 수만큼 홈의 'Calcifer 작업 공간' 폴더에 복사해서 디스크를 그만큼 더 써요. 너무 큰 폴더(파일 5,000개·200MB 넘음)는 복사하지 않아요.":
    "The folder is copied once per version into the 'Calcifer 작업 공간' folder in your home folder, so it uses that much more disk space. Very large folders (over 5,000 files or 200MB) aren't copied.",
  "예: 소개 페이지를 더 따뜻한 말투로 바꿔 줘": "e.g. Make the about page sound warmer",
  "맡길 일": "What to do",
  "몇 개를 받을까요?": "How many versions?",
  "{n}개": ["{n}", "{n}"],
  "사본 만드는 중…": "Making copies…",
  "안 {n}개 받기": ["Get {n} version", "Get {n} versions"],

  // ShareBox
  "묶었어요: {path}": "Bundled: {path}",
  "결과 공유": "Share results",
  "보낼 파일이 없어요.": "There are no files to send.",
  "zip 파일 하나로 묶어요. 비밀값이 들어 있을 것 같은 파일은 빼 두었어요. 넣기 전에 내용을 꼭 확인해 주세요.":
    "Bundles files into one zip. Files that may contain secrets are left out. Be sure to check the contents before adding them.",
  "파일이 커서 일부는 내용을 다 살펴보지 못했어요.": "Some files were too large to check fully.",
  "비밀값이 보여요": "Contains secrets",
  "비밀값 파일 같아요": "Looks like a secrets file",
  "{n}개 묶어 저장": ["Bundle and save {n}", "Bundle and save {n}"],
  // TeamBox(이슈 248)
  "함께 쓰기": "Work together",
  "이 폴더를 iCloud Drive·Dropbox·NAS 처럼 여러 사람이 함께 쓰는 곳에 두고 나누기를 켜면, 같은 폴더를 쓰는 사람끼리 대화와 결과를 볼 수 있어요. 한 사람이 파일을 바꾸는 동안 다른 사람의 변경은 기다려요.": "Keep this folder somewhere several people share, like iCloud Drive, Dropbox or a NAS, and turn on sharing: everyone using the same folder can see each other's chats and results. While one person changes files, other people's changes wait.",
  "{name} 님이 지금 이 폴더를 바꾸는 중이에요. 내 변경은 끝날 때까지 기다려요.": "{name} is changing this folder right now. Your changes will wait until they finish.",
  "다른 사람에게 보일 내 이름": "Your name as others see it",
  "예: 민지": "e.g. Alex",
  "나누기 끊기": "Stop sharing",
  "이 폴더의 내 대화를 나누는 중이에요. 기록 남기지 않는 대화는 나누지 않아요.": "Your chats in this folder are being shared. Chats that don't keep history are never shared.",
  "나누기 켜기": "Turn on sharing",
  "켜면 이 폴더 안 '.calcifer-team' 에 내 대화 목록과 결과가 적혀요. 기록 남기지 않는 대화는 나누지 않아요.": "When on, your chat list and results are written to '.calcifer-team' inside this folder. Chats that don't keep history are never shared.",
  "함께 쓰는 사람": "People sharing this folder",
  "이름 없음": "No name",
  "제목 없는 대화": "Untitled chat",
  "나눈 대화가 아직 없어요.": "No shared chats yet.",
  "아직 다른 사람이 없어요. 같은 폴더를 쓰는 사람이 나누기를 켜면 여기에 보여요.": "No one else yet. People appear here when they turn on sharing in the same folder.",
  "아직 아무도 나누기를 켜지 않았어요.": "No one has turned on sharing yet.",
  "끊기": "Stop",
  "요청": "Request",
  "바꾼 것": "Changes",
  "{name} 님이 지금 이 폴더를 바꾸는 중이에요. 나누기를 켜야 서로 기다려요.": "{name} is changing this folder right now. Turn on sharing so you wait for each other.",
  "나누기를 끊을까요? 이 폴더를 함께 쓰는 사람들에게 내 대화가 더는 보이지 않아요. 내 컴퓨터의 대화는 그대로예요. 폴더를 맞추는 서비스의 지난 기록에는 남을 수 있어요.": "Stop sharing? People using this folder will no longer see your chats. Your chats on this computer stay as they are. The sync service's version history may still keep them.",
  "저장 기록 열기": "Open history",
  "저장 기록에서 마친 뒤 이 창을 다시 열어 주세요. 대화 ⋯ 메뉴 › 공유…에 있어요.": "Finish in History, then open this window again from the chat ⋯ menu › Share….",
} satisfies Dict;
