//! 저장 기록·폴더(gitview·snapshot·share·workspace·folders·files)
pub const ENTRIES: &[(&str, &str)] = &[
    (
        "이 폴더의 git 설정에 명령을 실행하는 항목이 있어 안전을 위해 읽지 않았어요.",
        "This folder's git settings can run commands, so it was not read for safety.",
    ),
    (
        "저장 기록 번호가 올바르지 않아요.",
        "The checkpoint number is not valid.",
    ),
    ("git 이 없어요.", "Git is not installed."),
    (
        "이 저장 기록을 읽지 못했어요.",
        "Could not read this checkpoint.",
    ),
    (
        "# Calcifer 가 기록을 시작하며 만든 목록이에요. 여기 적은 것은 기록에 남기지 않아요.",
        "# Calcifer made this list when it started the history. Files listed here are not saved in the history.",
    ),
    (
        "이 폴더는 더 큰 저장 기록(상위 폴더) 안에 있어요. 상위 폴더를 연 대화에서 해 주세요.",
        "This folder is inside a bigger history (a parent folder). Do this in a chat that opened the parent folder.",
    ),
    (
        "기록에 안 남긴 변경이 있어요. 먼저 기록을 남긴 뒤 다시 해 주세요.",
        "There are changes not saved to the history yet. Save a checkpoint first, then try again.",
    ),
    (
        "이 폴더는 아직 기록을 남기지 않고 있어요.",
        "This folder is not keeping a history yet.",
    ),
    (
        "이 폴더의 기록이 폴더 밖 저장소를 가리키고 있어 안전을 위해 바꾸지 않았어요.",
        "This folder's history points to a repository outside the folder, so it was not changed for safety.",
    ),
    (
        "지금 상태를 읽지 못했어요.",
        "Could not read the current state.",
    ),
    (
        "바뀔 파일을 읽지 못했어요.",
        "Could not read the files that would change.",
    ),
    (" 외 {n}개", " and {n} more"),
    (
        "기록에서 빼 둔 파일이 덮이거나 지워질 수 있어서 하지 않았어요: {names}{more}. 그 파일을 다른 곳에 옮겨 둔 뒤 다시 해 주세요.",
        "Files kept out of the history could be overwritten or deleted, so nothing was done: {names}{more}. Move those files somewhere else, then try again.",
    ),
    (
        "지난 기록 하나를 꺼내 보는 중이라 하지 않았어요. 브랜치로 돌아간 뒤 해 주세요.",
        "You are looking at an older checkpoint, so nothing was done. Go back to a branch, then try again.",
    ),
    ("파일 {n}개 바꿈", "{n} file changed\u{1f}{n} files changed"),
    (
        "브랜치 이름은 글자·숫자·'-'·'_' 로 40자까지 써 주세요.",
        "A branch name can use letters, numbers, '-' and '_', up to 40 characters.",
    ),
    (
        "그 브랜치를 찾지 못했어요. 다시 불러온 뒤 골라 주세요.",
        "Could not find that branch. Reload the list and pick again.",
    ),
    (
        "이미 기록을 남기고 있는 폴더예요.",
        "This folder is already keeping a history.",
    ),
    ("폴더를 찾지 못했어요.", "Could not find the folder."),
    (
        "홈 폴더나 디스크 맨 위는 기록을 시작하지 않아요. 일하는 폴더를 따로 만들어 열어 주세요.",
        "History is not started in your home folder or the top of a disk. Open a separate working folder instead.",
    ),
    (
        "이 폴더의 .git 이 망가져 있어 시작하지 않았어요.",
        "This folder's .git is broken, so history was not started.",
    ),
    ("기록을 시작하지 못했어요.", "Could not start the history."),
    (
        "폴더의 파일을 읽지 못했어요.",
        "Could not read the files in the folder.",
    ),
    (
        "파일이 너무 많아요({count}개). 일하는 폴더만 따로 열어 기록을 시작해 주세요.",
        "There are too many files ({count}). Open just your working folder and start the history there.",
    ),
    ("기록 시작", "Start history"),
    (
        "첫 기록을 남기지 못했어요.",
        "Could not save the first checkpoint.",
    ),
    (
        "기록을 시작했어요. 지금 파일 {n}개를 첫 기록으로 남겼어요.",
        "History started. Saved {n} file as the first checkpoint.\u{1f}History started. Saved {n} files as the first checkpoint.",
    ),
    (
        "기록에 남길 변경이 없어요.",
        "There are no changes to save.",
    ),
    ("기록을 남기지 못했어요.", "Could not save a checkpoint."),
    (
        "기록을 남겼어요({hash}). 파일 {n}개.",
        "Saved a checkpoint ({hash}). {n} file.\u{1f}Saved a checkpoint ({hash}). {n} files.",
    ),
    (
        "기록 번호가 올바르지 않아요.",
        "The checkpoint number is not valid.",
    ),
    (
        "그 기록을 찾지 못했어요.",
        "Could not find that checkpoint.",
    ),
    (
        "지금과 같은 상태라 돌아갈 것이 없어요.",
        "It is already in that state, so there is nothing to go back to.",
    ),
    (
        "그때 상태로 바꾸지 못했어요. 아무것도 바꾸지 않았어요.",
        "Could not change to that state. Nothing was changed.",
    ),
    (
        "그때 상태로 바꾸다 멈췄어요. 폴더 일부가 바뀌었을 수 있어요. 저장 기록 칸을 다시 불러와 확인해 주세요.",
        "Stopped while changing to that state. Some files in the folder may have changed. Reload the history panel to check.",
    ),
    (
        "돌아가기: {short_hash} ({subject}) 상태로",
        "Went back to {short_hash} ({subject})",
    ),
    (
        "돌아간 상태를 기록하지 못해 원래대로 두었어요.",
        "Could not save the restored state, so everything was put back as it was.",
    ),
    (
        "'{subject}' 때 상태로 돌아갔어요. 지금까지의 기록은 그대로 있어요.",
        "Went back to the state at '{subject}'. All earlier checkpoints are still there.",
    ),
    (
        "먼저 기록을 하나 남긴 뒤 시도를 시작해 주세요.",
        "Save a checkpoint first, then start a try.",
    ),
    (
        "'{n}' 브랜치가 이미 있어요. 다른 이름을 써 주세요.",
        "A branch named '{n}' already exists. Use a different name.",
    ),
    ("시도를 시작하지 못했어요.", "Could not start the try."),
    (
        "'{n}' 시도를 시작했어요. '{from}' 브랜치는 그대로예요.",
        "Started the '{n}' try. The '{from}' branch is unchanged.",
    ),
    ("이미 그 브랜치예요.", "You are already on that branch."),
    ("브랜치를 바꾸지 못했어요.", "Could not switch branches."),
    (
        "'{n}' 브랜치로 옮겼어요. 폴더 파일이 그 브랜치 상태로 바뀌었어요.",
        "Moved to the '{n}' branch. The files in the folder now match that branch.",
    ),
    (
        "지금 브랜치는 자기 자신에 합칠 수 없어요.",
        "A branch cannot be merged into itself.",
    ),
    (
        "합칠 기록이 없어요. 이미 다 들어와 있어요.",
        "There is nothing to merge. Everything is already in.",
    ),
    ("'{n}' 시도를 합침", "Merged the '{n}' try"),
    (
        "합치지 못하고 멈췄어요. 저장 기록 칸을 다시 불러와 확인해 주세요.",
        "The merge stopped without finishing. Reload the history panel to check.",
    ),
    (
        "두 브랜치가 같은 곳을 서로 다르게 바꿔서 합치지 못했어요. 아무것도 바꾸지 않았어요. AI 에게 \"'{n}' 브랜치를 '{into}' 에 합쳐 줘\"라고 하면 하나씩 맞춰 줘요.",
        "The two branches changed the same place in different ways, so they were not merged. Nothing was changed. Ask the AI to \"merge '{n}' into '{into}'\" and it will match them up one by one.",
    ),
    (
        "'{name}' 시도의 기록 {n}개를 '{into}' 브랜치에 합쳤어요.",
        "Merged {n} checkpoint from the '{name}' try into the '{into}' branch.\u{1f}Merged {n} checkpoints from the '{name}' try into the '{into}' branch.",
    ),
    (
        "지금 쓰는 브랜치는 지울 수 없어요. 다른 브랜치로 옮긴 뒤 지워 주세요.",
        "You cannot delete the branch you are on. Move to another branch, then delete it.",
    ),
    ("브랜치를 지우지 못했어요.", "Could not delete the branch."),
    ("'{n}' 브랜치를 지웠어요.", "Deleted the '{n}' branch."),
    (
        "GitHub 저장소와 아직 이어져 있지 않아요. GitHub 에 빈 저장소를 만든 뒤 AI 에게 \"이 폴더를 그 저장소에 올려 줘\"라고 해 주세요.",
        "This folder is not connected to a GitHub repository yet. Create an empty repository on GitHub, then ask the AI to \"upload this folder to that repository\".",
    ),
    (
        "아직 GitHub 에 올리지 않은 브랜치예요. 먼저 '올리기'를 해 주세요.",
        "This branch has not been uploaded to GitHub yet. Upload it first.",
    ),
    (
        "GitHub 저장소 주소로 이어진 원격만 올리고 받아요. 이 폴더의 원격 주소가 GitHub 이 아니거나, 올리는 주소가 받는 주소와 달라요.",
        "Only a GitHub repository can be used to upload and download. This folder's remote is not GitHub, or the upload address differs from the download address.",
    ),
    (
        "GitHub 에 이 컴퓨터에 없는 기록이 있어서 올리지 않았어요. 먼저 '받기'를 해 주세요.",
        "GitHub has checkpoints this computer does not have, so nothing was uploaded. Download first.",
    ),
    (
        "GitHub 이 제때 답하지 않았어요. 인터넷 연결을 확인하고 다시 해 주세요.",
        "GitHub did not respond in time. Check your internet connection and try again.",
    ),
    (
        "GitHub 에 연결하지 못했어요. 인터넷 연결을 확인해 주세요.",
        "Could not connect to GitHub. Check your internet connection.",
    ),
    (
        "GitHub 에 로그인하지 않았거나, 로그인한 계정에 이 저장소를 바꿀 권한이 없어요. 로그인 전이면 오른쪽 칸 '검토 요청'에서 로그인하고, 로그인했다면 쓰기 권한이 있는 계정인지 확인해 주세요.",
        "You're not signed in to GitHub, or the signed-in account can't change this repository. If you're not signed in, sign in from the right panel's Pull requests tab; if you are, check that the account has write access.",
    ),
    (
        "이 컴퓨터와 GitHub 에 서로 다른 기록이 있어서 그대로 받을 수 없어요. 아무것도 바꾸지 않았어요. AI 에게 \"GitHub 기록을 받아서 합쳐 줘\"라고 하면 맞춰 줘요.",
        "This computer and GitHub have different checkpoints, so they cannot be downloaded as they are. Nothing was changed. Ask the AI to \"download the GitHub checkpoints and merge them\" and it will match them up.",
    ),
    (
        "GitHub 처럼 인터넷 주소(https·ssh)로 이어진 저장소만 올리고 받아요.",
        "Only repositories connected by an internet address (https or ssh), like GitHub, can be uploaded and downloaded.",
    ),
    (
        "기록에 안 남긴 변경과 겹쳐서 받지 않았어요. 먼저 기록을 남겨 주세요.",
        "It overlaps with changes not saved to the history, so nothing was downloaded. Save a checkpoint first.",
    ),
    ("하지 못했어요. ({why})", "It did not work. ({why})"),
    (
        "GitHub 에 아직 받지 않은 기록이 {n}개 있어요.",
        "GitHub has {n} checkpoint you have not downloaded yet.\u{1f}GitHub has {n} checkpoints you have not downloaded yet.",
    ),
    (
        "GitHub 과 같아요. 받을 기록이 없어요.",
        "Same as GitHub. There is nothing to download.",
    ),
    (
        "올릴 기록이 없어요. 먼저 기록을 남겨 주세요.",
        "There are no checkpoints to upload. Save a checkpoint first.",
    ),
    (
        "올릴 기록이 없어요. GitHub 과 같아요.",
        "There are no checkpoints to upload. Same as GitHub.",
    ),
    (
        "기록 {n}개를 GitHub({repo}) 에 올렸어요.",
        "Uploaded {n} checkpoint to GitHub ({repo}).\u{1f}Uploaded {n} checkpoints to GitHub ({repo}).",
    ),
    (
        "'{branch}' 브랜치를 GitHub({repo}) 에 처음 올렸어요.",
        "Uploaded the '{branch}' branch to GitHub ({repo}) for the first time.",
    ),
    (
        "GitHub 에서 기록 {n}개를 받았어요. 폴더 파일이 그 상태로 바뀌었어요.",
        "Downloaded {n} checkpoint from GitHub. The files in the folder now match it.\u{1f}Downloaded {n} checkpoints from GitHub. The files in the folder now match them.",
    ),
    (
        "받을 기록이 없어요. GitHub 과 같아요.",
        "There is nothing to download. Same as GitHub.",
    ),
    (
        "GitHub 연결 프로그램(gh)이 필요해요. 검토 요청 칸의 안내대로 설치해 주세요.",
        "The GitHub connector (gh) is needed. Install it by following the instructions in the review requests panel.",
    ),
    (
        "GitHub 에 로그인해 주세요. 검토 요청 칸의 안내를 따라 주세요.",
        "Sign in to GitHub. Follow the instructions in the review requests panel.",
    ),
    (
        "이 브랜치의 검토 요청이 이미 있어요. 목록을 다시 불러와 주세요.",
        "A review request for this branch already exists. Reload the list.",
    ),
    (
        "기본 브랜치와 다른 기록이 없어서 검토 요청을 만들지 않았어요.",
        "There are no checkpoints different from the main branch, so no review request was created.",
    ),
    (
        "신호등을 본 뒤 새 기록이 올라와서 합치지 않았어요. 목록을 다시 불러와 검사 결과를 확인해 주세요.",
        "New checkpoints were uploaded after you saw the status lights, so nothing was merged. Reload the list and check the results.",
    ),
    (
        "저장소 규칙(필수 검사·검토) 때문에 아직 합칠 수 없어요. GitHub 페이지에서 무엇이 남았는지 확인해 주세요.",
        "It cannot be merged yet because of the repository rules (required checks or reviews). Check what is left on the GitHub page.",
    ),
    (
        "기본 브랜치와 부딪히는 곳이 있어서 합치지 못했어요. AI 에게 기본 브랜치를 받아서 맞춰 달라고 해 주세요.",
        "Some changes conflict with the main branch, so it was not merged. Ask the AI to download the main branch and match them up.",
    ),
    (
        "검토 요청 제목을 적어 주세요.",
        "Enter a title for the review request.",
    ),
    (
        "아직 올리지 않은 기록이 {n}개 있어요. 먼저 '올리기'를 해 주세요.",
        "You have {n} checkpoint that is not uploaded yet. Upload first.\u{1f}You have {n} checkpoints that are not uploaded yet. Upload first.",
    ),
    (
        "검토 요청을 만들었는지 확인하지 못했어요. 목록을 다시 불러와 주세요.",
        "Could not confirm that the review request was created. Reload the list.",
    ),
    (
        "검토 요청 정보가 오래됐어요. 목록을 다시 불러와 주세요.",
        "The review request information is out of date. Reload the list.",
    ),
    (
        "#{number} 을 합쳤어요. 이 컴퓨터에도 받으려면 기본 브랜치로 옮긴 뒤 '받기'를 눌러 주세요.",
        "Merged #{number}. To download it to this computer too, move to the main branch and press Download.",
    ),
    (
        "클라우드 브랜치 이름이 아니에요. '가져오기'를 다시 눌러 목록에서 골라 주세요.",
        "That is not a cloud branch name. Press Bring in again and pick from the list.",
    ),
    (
        "그 브랜치를 GitHub 에서 찾지 못했어요. '가져오기'를 다시 눌러 주세요.",
        "Could not find that branch on GitHub. Press Bring in again.",
    ),
    (
        "이 컴퓨터의 '{name}' 브랜치에 클라우드에 없는 기록이 있어서 하지 않았어요. AI 에게 \"'{name}' 브랜치를 클라우드 브랜치와 맞춰 줘\"라고 하면 하나씩 맞춰 줘요.",
        "This computer's '{name}' branch has checkpoints the cloud does not have, so nothing was done. Ask the AI to \"match the '{name}' branch with the cloud branch\" and it will match them up one by one.",
    ),
    (
        "클라우드 브랜치로 옮기지 못했어요. 저장 기록 칸을 다시 불러와 확인해 주세요.",
        "Could not move to the cloud branch. Reload the history panel to check.",
    ),
    (
        "클라우드 브랜치 '{name}' 로 옮겼어요. 폴더 파일이 클라우드가 한 일 상태로 바뀌었어요. 원래 '{f}' 브랜치는 그대로예요.",
        "Moved to the cloud branch '{name}'. The files in the folder now match what the cloud did. Your original '{f}' branch is unchanged.",
    ),
    (
        "클라우드 브랜치 '{name}' 로 옮겼어요. 폴더 파일이 클라우드가 한 일 상태로 바뀌었어요.",
        "Moved to the cloud branch '{name}'. The files in the folder now match what the cloud did.",
    ),
    (
        "사본을 뜨는 중에 멈췄어요.",
        "Stopped while making the backup copy.",
    ),
    (
        "변경 전 사본을 만들지 못해 이번 변경은 되돌릴 수 없어요. ({why})",
        "Could not make a backup copy before the change, so this change cannot be undone. ({why})",
    ),
    ("바뀐 파일이 없어요.", "No files changed."),
    ("{n}개를 만들고", "{n} created"),
    ("{n}개를 만들었어요.", "{n} created."),
    ("{n}개를 수정하고", "{n} changed"),
    ("{n}개를 수정했어요.", "{n} changed."),
    ("{n}개를 지우고", "{n} deleted"),
    ("{n}개를 지웠어요.", "{n} deleted."),
    ("새 파일  {p}", "New file  {p}"),
    ("바뀐 파일  {p}", "Changed file  {p}"),
    ("지운 파일  {p}", "Deleted file  {p}"),
    ("\n외 {n}개", "\nand {n} more"),
    ("파일 {head}\n{shown}{more}", "Files: {head}\n{shown}{more}"),
    (
        "폴더 밖 경로라 건너뛰어요: {rel}",
        "Skipped because the path is outside the folder: {rel}",
    ),
    (
        "{e}. 일부 파일은 제자리에 돌려놓지 못해 여기에 남겨 뒀어요: {place}",
        "{e}. Some files could not be put back and were left here: {place}",
    ),
    ("파일이 {n}개예요", "{n} file\u{1f}{n} files"),
    ("폴더가 {n}MB예요", "The folder is {n} MB"),
    ("폴더 밖 경로예요.", "The path is outside the folder."),
    (
        "비밀값이 들었을 수 있는 파일이라 내용을 보여 주지 않아요.",
        "This file may contain secrets, so its contents are not shown.",
    ),
    (
        "이 파일을 찾지 못했어요. 그 뒤에 지워졌을 수 있어요.",
        "Could not find this file. It may have been deleted since then.",
    ),
    (
        "사진이 커서(8MB 넘음) 여기서 보여 주지 않아요.",
        "The photo is big (over 8 MB), so it is not shown here.",
    ),
    (
        "이 문서에서 글을 읽지 못해 비교하지 못했어요.",
        "Could not read text from this document, so it could not be compared.",
    ),
    (
        "글로 된 파일이 아니라 바뀐 줄을 보여 줄 수 없어요.",
        "This is not a text file, so the changed lines cannot be shown.",
    ),
    (
        "대화 폴더를 열지 못했어요: {e}",
        "Could not open the chat folder: {e}",
    ),
    (
        "zip 파일을 저장하지 못했어요: {e}",
        "Could not save the zip file: {e}",
    ),
    (
        "zip 파일을 만들지 못했어요: {e}",
        "Could not make the zip file: {e}",
    ),
    (
        "작업 공간을 다루지 못했어요. ({e})",
        "Could not work with the workspace. ({e})",
    ),
    (
        "이 폴더 안에 작업 공간 자리가 있어서 따로 된 작업 공간을 만들 수 없어요. 하위 폴더에서 해 주세요.",
        "There is a workspace spot inside this folder, so a separate workspace cannot be made. Try it in a subfolder.",
    ),
    (
        "{why}. 너무 커서 따로 된 작업 공간을 만들 수 없어요.",
        "{why}. It is too big to make a separate workspace.",
    ),
    (
        "원래 폴더를 찾지 못했어요. 옮기거나 지웠을 수 있어요.",
        "Could not find the original folder. It may have been moved or deleted.",
    ),
    (
        "'{path}' 을(를) 넣지 못했어요. ({e})",
        "Could not put '{path}' in. ({e})",
    ),
    (
        "작업 공간 자리가 이상해 지우지 않았어요.",
        "The workspace location looks wrong, so nothing was deleted.",
    ),
    (
        "지침은 {GUIDE_MAX}자까지 적을 수 있어요.",
        "Instructions can be up to {GUIDE_MAX} characters.",
    ),
    (
        "항상 지킬 것은 {KEEP_MAX}줄까지예요.",
        "You can add up to {KEEP_MAX} lines to always follow.",
    ),
    (
        "항상 지킬 것은 한 줄에 {KEEP_CHARS}자까지예요.",
        "Each line to always follow can be up to {KEEP_CHARS} characters.",
    ),
    (
        "비밀 값처럼 보이는 글이 있어요. 지침에는 열쇠·비밀번호를 적지 말아 주세요.",
        "Something looks like a secret. Do not write keys or passwords in the instructions.",
    ),
    (
        "'{r}' 파일은 이 폴더 밖이라 고를 수 없어요.",
        "The file '{r}' is outside this folder, so it cannot be picked.",
    ),
    (
        "'{r}' 파일은 비밀값이 들어 있을 수 있어서 고를 수 없어요.",
        "The file '{r}' may contain secrets, so it cannot be picked.",
    ),
    (
        "'{r}' 파일은 이 폴더 밖을 가리켜서 고를 수 없어요.",
        "The file '{r}' points outside this folder, so it cannot be picked.",
    ),
    (
        "늘 참고할 파일은 {REFS_MAX}개까지예요.",
        "You can pick up to {REFS_MAX} files to always refer to.",
    ),
    (
        "폴더 지침을 저장하지 못했어요. 다시 눌러 보고, 계속 안 되면 Calcifer 를 다시 켜 주세요.",
        "Could not save the folder instructions. Try again, and if it keeps failing, restart Calcifer.",
    ),
    (
        "파일을 찾지 못했어요. 지워졌거나 이름이 바뀌었을 수 있어요.",
        "Could not find the file. It may have been deleted or renamed.",
    ),
    (
        "숨김 파일은 여기서 보여 주지 않아요.",
        "Hidden files are not shown here.",
    ),
    (
        "비밀값이 들었을 수 있는 파일이라 여기서 보여 주지 않아요. 꼭 봐야 하면 '앱에서 열기'를 눌러 주세요.",
        "This file may contain secrets, so it is not shown here. If you really need to see it, press 'Open in app'.",
    ),
    ("파일이 아니에요.", "This is not a file."),
    (
        "이 문서에서 글을 읽지 못했어요.",
        "Could not read text from this document.",
    ),
    (
        "글로 된 파일이 아니라 여기서 보여 주지 않아요.",
        "This is not a text file, so it is not shown here.",
    ),
];
