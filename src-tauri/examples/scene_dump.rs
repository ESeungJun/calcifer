//! 대화 기록 폴더를 화면 밖 캡처용 장면 자료로 바꾼다(#125).
//! cargo run -p calcifer-app --example scene_dump -- <기록 폴더> <지울 경로 머리> > scripts/verify/scenes/base.json
fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(data), Some(prefix)) = (args.next(), args.next()) else {
        eprintln!("사용법: scene_dump <기록 폴더> <지울 경로 머리>");
        std::process::exit(2);
    };
    let hide = [(prefix, "/Users/me".to_string())];
    match calcifer_app_lib::scene::dump(std::path::Path::new(&data), &hide) {
        Ok(text) => println!("{text}"),
        Err(e) => {
            eprintln!("장면을 만들지 못했어요: {e}");
            std::process::exit(1);
        }
    }
}
