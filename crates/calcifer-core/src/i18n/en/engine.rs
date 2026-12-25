//! AI 서비스·문서(engine·office·exportdoc·images·attach·markdown)
pub const ENTRIES: &[(&str, &str)] = &[
    // engine.rs: 모델 설명
    (
        "가장 똑똑해요. 어려운 일에 좋지만 느리고 사용량이 많이 들어요.",
        "The smartest. Great for hard tasks, but slower and uses more of your quota.",
    ),
    (
        "아주 똑똑해요. 길고 어려운 작업에 알맞아요.",
        "Very smart. Good for long, hard tasks.",
    ),
    (
        "빠르고 똑똑해요. 대부분의 일에 알맞아요.",
        "Fast and smart. Good for most tasks.",
    ),
    (
        "가장 빨라요. 짧고 쉬운 일에 좋고 사용량이 적게 들어요.",
        "The fastest. Good for short, easy tasks and uses little quota.",
    ),
    // engine.rs: 오류 안내
    ("시간이 너무 오래 걸렸어요", "It took too long"),
    ("로그인이 필요해요", "You need to sign in"),
    ("로그인한 뒤 다시 보내 주세요.", "Sign in, then send again."),
    (
        "이 계정에서 쓸 수 없는 모델이에요",
        "This account can't use that model",
    ),
    (
        "입력창 아래에서 모델을 '기본 모델', 생각할 시간을 '자동'으로 바꿔 다시 보내 주세요.",
        "Below the message box, set the model to 'Default model' and thinking time to 'Auto', then send again.",
    ),
    ("크레딧이 부족해요", "You're out of credits"),
    (
        "요금제나 크레딧을 확인하거나 다른 AI 서비스를 골라 주세요.",
        "Check your plan or credits, or choose another AI service.",
    ),
    ("AI 서비스가 붐벼요", "The AI service is busy"),
    (
        "잠시 뒤 다시 보내 주세요.",
        "Please send again in a moment.",
    ),
    (
        "풀리는 시각에 다시 보내거나 다른 AI 서비스를 골라 주세요.",
        "Send again when the limit resets, or choose another AI service.",
    ),
    (
        "연결이 끊겨서 멈췄어요",
        "Stopped because the connection dropped",
    ),
    (
        "인터넷 연결을 확인하고 다시 보내 주세요.",
        "Check your internet connection, then send again.",
    ),
    ("사용량 한도에 걸렸어요", "You've hit a usage limit"),
    (
        "중지했어요. 이 단계는 끝까지 하지 않았어요.",
        "Stopped. This step wasn't finished.",
    ),
    ("여기서 멈췄어요", "Stopped here"),
    (
        "새 요청을 먼저 하려고 멈췄어요",
        "Stopped to do your new request first",
    ),
    (
        "{title}. {action}\n\n자세한 내용\n{text}",
        "{title}. {action}\n\nDetails\n{text}",
    ),
    (
        "이유를 알 수 없어요. 다시 보내 보세요.",
        "The reason is unknown. Try sending it again.",
    ),
    (
        "Claude Code 응답을 확인하세요.",
        "Check the Claude Code response.",
    ),
    (
        "{name} 가 한도 값을 알려 주지 않았어요. 요금제 로그인으로 쓰는지 확인해 주세요.",
        "{name} didn't report its limits. Check that you're signed in with a plan.",
    ),
    (
        "{name} 설치와 로그인을 확인하세요.",
        "Check that {name} is installed and signed in.",
    ),
    (
        "{name} 를 실행하지 못했어요: {e}",
        "Couldn't run {name}: {e}",
    ),
    (
        "{minutes}분이 지나도 끝나지 않아 멈췄어요. 요청을 작게 나눠 다시 보내 주세요.",
        "It didn't finish after {minutes} minutes, so it was stopped. Split the request into smaller parts and send again.",
    ),
    (" (끝난 번호 {c})", " (exit code {c})"),
    ("응답이 없었어요", "No response"),
    (
        "로그인과 모델 설정을 확인하세요{code}. {detail}",
        "Check your sign-in and model settings{code}. {detail}",
    ),
    // office.rs
    ("그 밖의 {n}개", "{n} more"),
    (
        "한 번에 {max}개까지만 만들 수 있어요",
        "You can create up to {max} at a time",
    ),
    ("만들 내용을 읽지 못했어요", "Couldn't read what to create"),
    (
        "만들 내용의 모양이 맞지 않아요",
        "What to create isn't in the right format",
    ),
    ("만들 파일 이름이 없어요", "The file name is missing"),
    (
        "이 컴퓨터에 파일 만들기 도구가 없어요",
        "This computer doesn't have the tool to create files",
    ),
    ("만든 내용이 비어 있어요", "The created file is empty"),
    ("만들다가 멈췄어요({e})", "Stopped while creating ({e})"),
    (
        "엑셀·워드·파워포인트·PDF 파일만 만들 수 있어요",
        "Only Excel, Word, PowerPoint and PDF files can be created",
    ),
    (
        "이 폴더 밖에는 만들 수 없어요",
        "You can't create files outside this folder",
    ),
    ("폴더가 너무 깊어요", "The folder is nested too deeply"),
    (
        "그 폴더에는 만들 수 없어요",
        "You can't create files in that folder",
    ),
    ("작업 폴더를 찾지 못했어요", "Couldn't find the work folder"),
    (
        "이름에 쓸 수 없는 글자가 있어요",
        "The name has characters that aren't allowed",
    ),
    (
        "같은 이름의 링크나 폴더가 있어요",
        "A link or folder with the same name already exists",
    ),
    ("파일을 만들지 못했어요", "Couldn't create the file"),
    ("파일을 쓰지 못했어요", "Couldn't write the file"),
    ("폴더를 만들지 못했어요", "Couldn't create the folder"),
    // exportdoc.rs
    ("나", "Me"),
    ("나 ({meta})", "Me ({meta})"),
    ("폴더: {folder}", "Folder: {folder}"),
    ("첨부: {f}", "Attachment: {f}"),
    ("대화", "Chat"),
    // images.rs
    (
        "AI 가 만든 그림 {n}개를 폴더에 저장했어요: {files}.",
        "The AI made {n} image and saved it to the folder: {files}.\u{1f}The AI made {n} images and saved them to the folder: {files}.",
    ),
    // attach.rs
    (
        "'{name}' 은(는) 파일이 아니어서 제외했어요. 폴더는 첨부할 수 없어요.",
        "Left out '{name}' because it isn't a file. Folders can't be attached.",
    ),
    (
        "'{name}' 은(는) {mb}MB 보다 커서 제외했어요.",
        "Left out '{name}' because it's larger than {mb} MB.",
    ),
    (
        "한 번에 {max}개까지 첨부할 수 있어요.",
        "You can attach up to {max} files at a time.",
    ),
    // markdown.rs
    ("[그림: ", "[Image: "),
    ("답변", "Answer"),
    ("변경 계획", "Change plan"),
    ("안내", "Note"),
    ("변경 요약", "Change summary"),
    ("되돌리기", "Undo"),
    ("요청 확인 실패", "Couldn't check the request"),
    ("참고한 대화", "Chats used for reference"),
    ("한도", "Limit"),
    ("계획", "Plan"),
    ("만들기", "Create"),
    ("다듬기", "Polish"),
    ("안전 점검", "Safety check"),
    (
        "AI 프로그램을 업데이트해 주세요",
        "Please update the AI program",
    ),
    (
        "설치한 AI 프로그램이 오래돼 Calcifer 가 쓰는 실행 방법을 몰라요. 업데이트한 뒤 다시 보내 주세요.",
        "The installed AI program is too old to understand how Calcifer runs it. Update it, then send again.",
    ),
];
