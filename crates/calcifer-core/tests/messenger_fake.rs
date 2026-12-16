//! 가짜 메신저 서버 시험(이슈 247): 이 컴퓨터에 띄운 작은 HTTP 서버를 텔레그램 Bot API 대신 써서
//! 연결(getMe) → 받기(getUpdates) → 묶기·남의 글 거절 → 답 보내기(sendMessage) 를 실제 HTTP 로 돌린다.

use calcifer_core::messenger::{self as m, Action, Config};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// 서버가 받은 (경로, 본문)
type Log = Arc<Mutex<Vec<(String, String)>>>;

const TOKEN: &str = "123456:ABCdefGHIjklMNOpqrSTUvwxYZ0123456789";

/// (방법, 본문) 기록과 함께 방법별 답을 주는 서버. 주소를 돌려준다
fn serve(answers: Vec<(&'static str, u16, String)>) -> (String, Log) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", l.local_addr().unwrap());
    let log = Arc::new(Mutex::new(vec![]));
    let log2 = log.clone();
    std::thread::spawn(move || {
        for stream in l.incoming() {
            let Ok(mut s) = stream else { break };
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            let mut len = 0usize;
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                if h == "\r\n" || h.is_empty() {
                    break;
                }
                if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let path = first.split_whitespace().nth(1).unwrap_or("").to_string();
            let method = path.rsplit('/').next().unwrap_or("").to_string();
            log2.lock()
                .unwrap()
                .push((path.clone(), String::from_utf8_lossy(&body).to_string()));
            let (code, text) = answers
                .iter()
                .find(|(name, _, _)| *name == method)
                .map(|(_, c, t)| (*c, t.clone()))
                .unwrap_or((404, r#"{"ok":false,"description":"Not Found"}"#.into()));
            let res = format!(
                "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
            let _ = s.write_all(res.as_bytes());
        }
    });
    (addr, log)
}

#[test]
fn fake_server_round_trip() {
    let updates = r#"{"ok":true,"result":[
      {"update_id":40,"message":{"chat":{"id":7,"type":"private"},"from":{"id":70},"text":"/start CODE"}},
      {"update_id":41,"message":{"chat":{"id":8,"type":"private"},"from":{"id":80},"text":"남의 글"}},
      {"update_id":42,"message":{"chat":{"id":7,"type":"private"},"from":{"id":70},"text":"메뉴 정리해 줘"}}
    ]}"#;
    let (api, log) = serve(vec![
        (
            "getMe",
            200,
            r#"{"ok":true,"result":{"username":"calci_bot"}}"#.into(),
        ),
        ("getUpdates", 200, updates.into()),
        ("sendMessage", 200, r#"{"ok":true,"result":{}}"#.into()),
    ]);

    assert_eq!(m::get_me(&api, TOKEN).unwrap(), "calci_bot");
    // 연결할 때는 쌓여 있던 글(40~42) 뒤부터 받는다
    assert_eq!(m::latest_offset(&api, TOKEN).unwrap(), 43);

    let mut cfg = Config {
        token: TOKEN.into(),
        bot: "calci_bot".into(),
        api: Some(api.clone()),
        ..Default::default()
    };
    cfg.new_code(m::now());
    cfg.code = Some("CODE".into());
    let got = m::get_updates(&cfg, 0).unwrap();
    let acts: Vec<Action> = got.iter().map(|g| m::take(&mut cfg, g, m::now())).collect();
    assert_eq!(
        acts,
        vec![
            Action::Pair,
            Action::Ignore,
            Action::Task("메뉴 정리해 줘".into())
        ]
    );
    assert_eq!(cfg.offset, 43, "다음에는 받은 글 뒤부터");

    m::send(&cfg, 7, &m::summary("답이에요")).unwrap();

    let log = log.lock().unwrap();
    assert!(
        log.iter()
            .all(|(p, _)| p.starts_with(&format!("/bot{TOKEN}/")))
    );
    let upd = &log
        .iter()
        .find(|(p, b)| p.ends_with("/getUpdates") && b.contains("allowed_updates"))
        .unwrap()
        .1;
    assert!(upd.contains(r#""offset":0"#) && upd.contains(r#""allowed_updates":["message"]"#));
    let sent = &log
        .iter()
        .find(|(p, _)| p.ends_with("/sendMessage"))
        .unwrap()
        .1;
    assert!(
        sent.contains(r#""chat_id":7"#) && sent.contains("답이에요"),
        "{sent}"
    );
    // 남이 보낸 글(채팅 8)에는 아무것도 보내지 않았다
    assert!(!log.iter().any(|(_, b)| b.contains(r#""chat_id":8"#)));
}

#[test]
fn wrong_token_error_does_not_echo_the_token() {
    let (api, _) = serve(vec![(
        "getMe",
        401,
        r#"{"ok":false,"description":"Unauthorized"}"#.into(),
    )]);
    let e = m::get_me(&api, TOKEN).unwrap_err();
    assert!(!e.contains(TOKEN) && !e.contains("ABCdef"), "{e}");
    assert!(e.contains("토큰"), "{e}");
}

#[test]
fn custom_server_must_be_https_or_this_computer() {
    let mut c = Config {
        token: TOKEN.into(),
        ..Default::default()
    };
    c.api = Some("http://evil.example".into());
    assert_eq!(c.api(), m::DEFAULT_API);
    c.api = Some("http://127.0.0.1:9".into());
    assert_eq!(c.api(), "http://127.0.0.1:9");
}
