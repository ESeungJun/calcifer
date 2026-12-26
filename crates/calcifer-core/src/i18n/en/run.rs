//! 대화 실행(run·store·view·usage·progress)
pub const ENTRIES: &[(&str, &str)] = &[
    // run.rs: 읽기만·확인 방식 안내
    (
        "이 폴더는 '읽기만'이라 파일을 바꾸지 않았어요. 바꾸려면 폴더 지침에서 끄고 다시 보내 주세요.",
        "This folder is read-only, so no files were changed. To allow changes, turn it off in the folder instructions and send again.",
    ),
    (
        "확인 방식이 '믿고 맡기기'라서 바로 바꿔요. 끝난 뒤 '변경 되돌리기'로 돌릴 수 있어요. 설정 › 일반 › 확인 방식에서 바꿀 수 있어요.",
        "Your approval setting is Trust, so changes start right away. You can undo them afterward with Undo changes. You can change this in Settings › General › How to confirm.",
    ),
    (
        "이 컴퓨터에서는 명령을 안전하게 실행할 수 없어서 명령 없이 파일만 바꿔요.",
        "Commands can't be run safely on this computer, so only files will be changed, without commands.",
    ),
    // run.rs: 보내기·기록
    (
        "다시 보낼 요청을 찾지 못했어요. 대화가 바뀌었을 수 있어요.",
        "Couldn't find the message to resend. The chat may have changed.",
    ),
    // run/handoff.rs: 한도로 멈춘 일 이어받기
    ("넘기는 중", "Handing over"),
    (
        "앞에서 바꾼 것도 되돌릴 수 없게 돼요.",
        "Earlier changes can't be undone either.",
    ),
    (
        "이 카드로는 이어서 할 수 없어요. 대화가 바뀌었을 수 있어요.",
        "Can't continue from this card. The chat may have changed.",
    ),
    (
        "Codex 는 폴더 밖 파일도 읽을 수 있어서 메신저로 맡긴 일에는 쓰지 않아요. 다른 AI 를 골라 주세요.",
        "Codex can read files outside the folder, so it isn't used for requests from a messenger. Choose another AI.",
    ),
    ("이어 하기", "Continue"),
    ("{ai} 로 이어 하기", "Continue with {ai}"),
    ("{ai} 로 이어 하기 (자동)", "Continue with {ai} (automatic)"),
    (
        "이 대화는 아직 작업 중이에요.",
        "This chat is still working.",
    ),
    (
        "새 요청을 먼저 하려고 여기서 멈췄어요.",
        "Stopped here to do your new request first.",
    ),
    (
        "이 대화가 작업 중이라 바꿀 수 없어요.",
        "This chat is working, so you can't change it now.",
    ),
    ("그 판을 찾지 못했어요.", "Couldn't find that version."),
    (
        "대화 기록을 저장하지 못했어요: {e}",
        "Couldn't save the chat history: {e}",
    ),
    (
        "폴더를 찾지 못했어요. 옮겼거나 이름을 바꿨다면 '새 대화'에서 폴더를 다시 골라 주세요.",
        "Couldn't find the folder. If you moved or renamed it, choose it again from 'New chat'.",
    ),
    (
        "폴더를 찾지 못했어요. 폴더가 옮겨졌거나 지워졌는지 확인해 주세요.",
        "Couldn't find the folder. Check whether it was moved or deleted.",
    ),
    (
        "작업 폴더가 처음 고른 곳이 아닌 다른 곳을 가리키고 있어서 멈췄어요. 폴더를 원래대로 돌려놓거나, '새 대화'에서 폴더를 다시 골라 주세요.",
        "Stopped because this chat's folder now points somewhere other than the folder you first picked. Put the folder back, or pick the folder again in 'New chat'.",
    ),
    ("새 대화", "New chat"),
    (
        "일부 변경이 거부됐어요({denied}). 실제로 바뀐 파일을 확인해 주세요.{blocked}",
        "Some changes were refused ({denied}). Please check which files actually changed.{blocked}",
    ),
    (
        "\n설정 → 기억에서 수정하거나 지울 수 있어요.",
        "\nYou can edit or delete it in Settings → Memory.",
    ),
    (
        "이렇게 바꿀 수 있어요(지금은 바꾸지 않았어요).\n\n{shown}",
        "Here is how it could be changed (nothing was changed yet).\n\n{shown}",
    ),
    (
        "구체적인 계획이 없어요. 요청을 더 자세히 적어 주세요.",
        "There's no specific plan. Please describe your request in more detail.",
    ),
    // run.rs: 사본·확인·차례
    ("사본 보관 중", "Saving a backup"),
    ("확인 기다림", "Waiting for your OK"),
    ("시작 중", "Starting"),
    ("폴더 차례 기다림", "Waiting for the folder"),
    (
        "변경 전 사본을 만들지 못해 이번 변경은 되돌릴 수 없어요. ({e})",
        "Couldn't save a backup before the change, so this change can't be undone. ({e})",
    ),
    (
        "중지했어요. 파일은 바꾸지 않았어요.",
        "Stopped. No files were changed.",
    ),
    ("파일을 바꾸지 않았어요.", "No files were changed."),
    (
        "계획 수정을 부탁하셔서 파일은 아직 바꾸지 않았어요.",
        "You asked for changes to the plan, so no files were changed yet.",
    ),
    (
        "그사이 다른 대화가 이 폴더를 바꿔 사본을 다시 만들려 했는데 실패했어요. 되돌릴 수 없어서 파일을 바꾸지 않았어요. 다시 보내 주세요.",
        "Another chat changed this folder in the meantime, and saving a new backup failed. Since it couldn't be undone, no files were changed. Please send again.",
    ),
    (
        "변경 전 사본을 다시 만들지 못해 이번 변경은 되돌릴 수 없어요.",
        "Couldn't save a new backup before the change, so this change can't be undone.",
    ),
    // run.rs: 지우기·명령 선택
    (
        "지울 파일 {n}개를 지워도 된다고 했어요.",
        "You allowed deleting {n} file.\u{1f}You allowed deleting {n} files.",
    ),
    (
        "지울 파일 {n}개는 남기기로 했어요.",
        "You chose to keep {n} file that was going to be deleted.\u{1f}You chose to keep {n} files that were going to be deleted.",
    ),
    (
        "명령 {n}개를 실행해도 된다고 했어요.",
        "You allowed running {n} command.\u{1f}You allowed running {n} commands.",
    ),
    (
        "연결한 도구와 함께 쓸 수 없어 명령 {n}개는 실행하지 않아요.",
        "Commands can't run together with connected tools, so {n} command(s) won't run.",
    ),
    (
        "이 AI 에 붙일 수 있는 연결이 없어, 연결한 도구로 할 일 {n}개는 하지 않아요.",
        "This AI has no connection it can use, so {n} task(s) for connected tools won't be done.",
    ),
    (
        "연결한 도구로 할 일 {n}개를 해도 된다고 했어요. 결과는 아래 작업 내역에서 볼 수 있어요.",
        "You allowed {n} thing(s) with connected tools. See the work log below for the result.",
    ),
    (
        "연결한 도구로 할 일 {n}개는 하지 않아요. 필요하면 다시 요청해 주세요.",
        "{n} thing(s) with connected tools won't be done. Ask again if you need them.",
    ),
    (
        "명령 {n}개는 실행하지 않기로 했어요.",
        "You chose not to run {n} command.\u{1f}You chose not to run {n} commands.",
    ),
    (
        "지운 파일을 확인하지 못했어요. ({e})",
        "Couldn't check for deleted files. ({e})",
    ),
    (
        "지울 파일 {n}개는 되돌리기로 살릴 수 없거나 이미 없어서 지우지 않았어요.",
        "{n} file wasn't deleted because it can't be restored by undo or is already gone.\u{1f}{n} files weren't deleted because they can't be restored by undo or are already gone.",
    ),
    (
        "지워도 된다고 한 파일 {n}개를 지웠어요. 되돌리기로 다시 살릴 수 있어요.",
        "Deleted {n} file you allowed. You can bring it back with undo.\u{1f}Deleted {n} files you allowed. You can bring them back with undo.",
    ),
    (
        "변경 전 사본이 없어서 지울 파일은 지우지 않았어요. 필요하면 직접 지워 주세요.",
        "There's no backup from before the change, so the files to delete were kept. Delete them yourself if needed.",
    ),
    (
        "변경 전 사본이 없어서 남기기로 한 파일이 그대로 있는지 확인하지 못했어요.",
        "There's no backup from before the change, so I couldn't check that the files you chose to keep are still there.",
    ),
    // run.rs: 변경 요약·되돌리기
    (
        "변경 전 사본이 없어서 바뀐 파일 목록을 보여 드릴 수 없어요.",
        "There's no backup from before the change, so I can't show the list of changed files.",
    ),
    (
        "바뀐 파일을 비교하지 못했어요. ({e})",
        "Couldn't compare the changed files. ({e})",
    ),
    ("되돌릴 변경이 없어요.", "There's no change to undo."),
    (
        "바뀐 내용을 볼 수 있는 변경이 없어요.",
        "There's no change to show details for.",
    ),
    (
        "바뀐 내용을 비교하지 못했어요. ({e})",
        "Couldn't compare the changes. ({e})",
    ),
    (
        "AI 가 이 폴더에서 작업 중이에요. 끝난 뒤 다시 해 주세요.",
        "The AI is working in this folder. Please try again after it finishes.",
    ),
    (
        "다른 대화가 이 폴더를 바꾸는 중이에요. 끝난 뒤 다시 해 주세요.",
        "Another chat is changing this folder. Please try again after it finishes.",
    ),
    (
        "이 대화가 작업 중이라 되돌릴 수 없어요.",
        "This chat is working, so you can't undo now.",
    ),
    (
        "다른 대화가 이 폴더를 바꾸는 중이에요. 끝난 뒤 다시 눌러 주세요.",
        "Another chat is changing this folder. Please try again after it finishes.",
    ),
    ("되돌리지 못했어요. ({e})", "Couldn't undo. ({e})"),
    (
        "고른 파일 {n}개를 변경 전으로 되돌렸어요. 나머지 변경은 그대로예요.",
        "Undid {n} selected file to how it was before. The other changes stay.\u{1f}Undid {n} selected files to how they were before. The other changes stay.",
    ),
    (
        "변경 전으로 되돌렸어요. 파일 {n}개를 원래대로 돌렸어요.",
        "Undid the changes. Restored {n} file to how it was.\u{1f}Undid the changes. Restored {n} files to how they were.",
    ),
    (
        "그 변경으로는 되돌릴 수 없어요. 대화가 바뀌었을 수 있어요.",
        "Can't go back to that change. The chat may have changed.",
    ),
    (
        "그 변경의 사본을 찾지 못했어요.",
        "Couldn't find the backup for that change.",
    ),
    (
        "앞선 변경 전으로 되돌렸어요. 변경 {undo}개를 되돌려 파일 {count}개를 원래대로 돌렸어요.",
        "Went back to before an earlier change. Undid {undo} change(s) and restored {count} file(s) to how they were.",
    ),
    // run.rs: 이어받기·지우기·이름
    ("새 대화를 만들지 못했어요.", "Couldn't create a new chat."),
    ("가져올 글이 없어요.", "There's nothing to import."),
    (
        "작업 중인 대화는 지울 수 없어요. 먼저 중지해 주세요.",
        "You can't delete a chat that is working. Please stop it first.",
    ),
    (
        "이 대화의 변경을 되돌리는 중이에요. 끝난 뒤 다시 지워 주세요.",
        "This chat's changes are being undone. Please delete it after that finishes.",
    ),
    ("이름을 적어 주세요.", "Please enter a name."),
    // run.rs: 안내 글
    (
        "지우지 않기로 한 파일 {n}개를 되살렸어요.",
        "Restored {n} file you chose not to delete.\u{1f}Restored {n} files you chose not to delete.",
    ),
    ("\n- 외 {n}개", "\n- and {n} more"),
    (
        "\n지우려면 다시 요청하고 '이 파일들을 지워도 돼요'를 체크해 주세요. 옮기거나 이름을 바꾼 파일이면 옛 파일이 함께 남아 있어요.",
        "\nTo delete them, ask again and check 'It's OK to delete these files'. If a file was moved or renamed, the old file is still there too.",
    ),
    (
        "문서 {n}개를 만들었어요: {files}.",
        "Created {n} document: {files}.\u{1f}Created {n} documents: {files}.",
    ),
    (
        "{files} 는 만들지 못했어요. 다시 요청해 주세요.",
        "Couldn't create {files}. Please ask again.",
    ),
    (
        "허용하지 않은 명령은 막았어요: {cmds}{more}. 그 명령이 꼭 필요하면 다시 요청할 때 그 명령도 실행해 달라고 적고, 계획 카드에서 허용해 주세요.",
        "Commands you didn't allow were blocked: {cmds}{more}. If you need them, ask again, say you want those commands run, and allow them on the plan card.",
    ),
    // run/queue.rs
    (
        "맡겨 둔 요청이 {QUEUE_MAX}개라 더 넣을 수 없어요. 앞 요청이 끝난 뒤 보내 주세요.",
        "You already have {QUEUE_MAX} queued requests, so you can't add more. Please send after an earlier one finishes.",
    ),
    ("맡겨 둔 요청이 없어요.", "There are no queued requests."),
    ("그 요청을 찾지 못했어요.", "Couldn't find that request."),
    // progress.rs
    ("할 일을 적어 주세요.", "Please enter a to-do."),
    (
        "할 일은 {TEXT_CHARS}자까지 적을 수 있어요.",
        "A to-do can be up to {TEXT_CHARS} characters.",
    ),
    (
        "할 일을 저장하지 못했어요. 다시 해 주세요.",
        "Couldn't save the to-do. Please try again.",
    ),
    (
        "할 일은 {MAX_ITEMS}개까지예요. 완료 목록을 정리해 주세요.",
        "You can keep up to {MAX_ITEMS} to-dos. Please delete finished ones.",
    ),
    ("그 할 일을 찾지 못했어요.", "Couldn't find that to-do."),
    // store.rs
    (
        "켤 때 읽지 못한 파일이라 덮어쓰지 않았어요. 앱을 다시 켜 주세요.",
        "This file couldn't be read at startup, so it wasn't overwritten. Please restart the app.",
    ),
    (
        "대화 기록 파일을 지금 읽지 못했어요. 기록은 그대로 있어요. 다른 프로그램이 쓰고 있을 수 있으니 잠시 뒤 앱을 다시 켜 주세요. 그전까지 새 대화는 저장되지 않아요.",
        "The chat history file can't be read right now. Your history is still there. Another program may be using it, so please restart the app in a moment. Until then, new chats won't be saved.",
    ),
    (
        "\n원래 파일을 보관하지 못해 새 대화는 저장되지 않아요. 앱을 다시 켜 주세요.",
        "\nThe original file couldn't be set aside, so new chats won't be saved. Please restart the app.",
    ),
    (
        "설정 파일을 지금 읽지 못해 기본 설정으로 켰어요. 원래 설정은 그대로 있으니 앱을 다시 켜 주세요. 그전까지 바꾼 설정은 저장되지 않아요.",
        "The settings file can't be read right now, so Calcifer started with default settings. Your settings are still there, so please restart the app. Until then, changes to settings won't be saved.",
    ),
    (
        "예기치 않은 문제로 멈췄어요. 다시 보내 보세요.",
        "Something went wrong and this stopped. Please try sending it again.",
    ),
    (
        "폴더 안의 파일이 계속 바뀌고 있어요",
        "Files in the folder keep changing",
    ),
    (
        "대화 기록 파일을 읽지 못해 새 기록으로 시작했어요.",
        "Couldn't read the chat history file, so Calcifer started with a fresh history.",
    ),
    (
        "\n원래 파일은 {k} 로 보관했어요.",
        "\nThe original file was kept as {k}.",
    ),
    (
        "대화 기록 {dropped}개를 읽지 못해 건너뛰었어요.",
        "Couldn't read {dropped} chat(s), so they were skipped.",
    ),
    (
        "대화의 이전 답 {lost}개를 읽지 못해 뺐어요. 대화는 그대로예요.",
        "Couldn't read {lost} earlier answer(s), so they were left out. Your chats are intact.",
    ),
    // usage.rs
    ("{n}일", "{n} day\u{1f}{n} days"),
    ("{n}시간", "{n} hour\u{1f}{n} hours"),
    ("{m}분", "{m} min"),
    ("기억했어요: ", "Remembered: "),
    (
        "{why}. 너무 커서 이번 변경은 되돌릴 수 없어요.",
        "{why}. It's too big, so this change can't be undone.",
    ),
];
