//! 앱 안 작은 HTTP 서버의 공용 뼈대(이슈 430). 같은 와이파이 링크(`lan`)·휴대폰 확인(`approve`)·미리보기(`preview`)가 쓴다.
//!
//! 여기서 지키는 것: 한 번에 받는 연결 수, 머리·본문 크기와 읽기 기한, 응답이 멈췄을 때 끊기, 파일을 메모리에 통째로
//! 올리지 않기, 확인한 파일과 실제로 연 파일이 같은지. 누구에게 무엇을 보여 줄지(열쇠·숨김·비밀값)는 부르는 쪽이 정한다.
//! 요청마다 연결 하나만 쓴다(`Connection: close`).

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, Semaphore};

/// 한 번에 받는 연결 수(이슈 418: 빈 연결 수백 개로 파일 핸들을 다 쓰지 못하게). 차면 자리가 날 때까지 받지 않는다
const MAX_CONN: usize = 32;
/// 다른 기기 하나가 함께 여는 연결 수. 한 기기가 자리를 다 잡아 휴대폰을 막지 못하게(이슈 475). 브라우저는 6개까지 연다.
/// 이 컴퓨터 안(미리보기)은 창이 여럿이라 세지 않는다
const MAX_PEER: usize = 8;
/// 머리(와 본문)를 다 받을 때까지의 기한. 조금씩 보내며 자리를 붙잡아 두지 못하게 전체에 건다(이슈 303)
const HEAD_WAIT: Duration = Duration::from_secs(5);
/// [`Rules::stall`] 의 보통 값. 전체 시간이 아니라서 큰 파일도 느린 와이파이로 끝까지 간다
pub const STALL: Duration = Duration::from_secs(30);
const MAX_HEAD: usize = 16 * 1024;
const CHUNK: usize = 64 * 1024;

/// 서버마다 다른 규칙
pub struct Rules {
    /// 받는 본문 크기. 넘으면 413. 0 이면 본문을 보지 않는다
    pub max_body: usize,
    /// 한 조각([`CHUNK`])을 이 안에 넘기지 못하면 끊는다
    pub stall: Duration,
    /// 모든 응답(413 포함)에 붙는 머리 칸
    pub always: &'static [(&'static str, &'static str)],
}

/// 요청 하나. `head` 는 첫 줄과 머리 칸 전체(빈 줄 앞까지)
pub struct Request {
    pub head: String,
    pub body: Vec<u8>,
    /// 연결이 들어온 이 컴퓨터의 주소(`IP:포트`). 상대가 적어 보내는 Host 와 달리 꾸밀 수 없다
    pub to: String,
}

impl Request {
    /// (방식, 경로)
    pub fn line(&self) -> (&str, &str) {
        let mut first = self.head.lines().next().unwrap_or("").split(' ');
        (first.next().unwrap_or(""), first.next().unwrap_or(""))
    }

    /// 머리 칸 값(이름은 소문자로 부른다)
    pub fn field(&self, name: &str) -> Option<&str> {
        field(&self.head, name)
    }
}

fn field<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines()
        .skip(1)
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
}

#[derive(Debug)]
enum Body {
    Text(Vec<u8>),
    /// 확인을 마친 뒤 열어 둔 파일, 시작 위치, 보낼 길이. 경로로 다시 열지 않는다(확인과 열기 사이에 링크를 바꿔치기하지 못하게)
    File(std::fs::File, u64, u64),
}

/// 계속 보내도 되는지
type Alive = Box<dyn Fn() -> bool + Send>;

/// 응답 하나. `extra` 는 이 응답만의 머리 칸(쿠키·보낼 곳 등)
pub struct Reply {
    pub status: u16,
    pub kind: &'static str,
    body: Body,
    pub extra: Vec<(&'static str, String)>,
    alive: Option<Alive>,
}

impl Reply {
    pub fn new(status: u16, kind: &'static str, body: impl Into<Vec<u8>>) -> Reply {
        Reply {
            status,
            kind,
            body: Body::Text(body.into()),
            extra: vec![],
            alive: None,
        }
    }

    /// 연 파일의 `start` 부터 `len` 바이트
    pub fn file(
        status: u16,
        kind: &'static str,
        file: std::fs::File,
        start: u64,
        len: u64,
    ) -> Reply {
        Reply {
            body: Body::File(file, start, len),
            ..Reply::new(status, kind, "")
        }
    }

    pub fn text(status: u16, msg: &str) -> Reply {
        Reply::new(status, "text/plain; charset=utf-8", msg)
    }

    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Reply {
        self.extra.push((name, value.into()));
        self
    }

    /// 파일 조각을 읽기 전마다 물어, 아니면 거기서 끊는다(보내는 사이 링크를 끈 때)
    pub fn while_alive(mut self, alive: impl Fn() -> bool + Send + 'static) -> Reply {
        self.alive = Some(Box::new(alive));
        self
    }

    pub fn len(&self) -> u64 {
        match &self.body {
            Body::Text(b) => b.len() as u64,
            Body::File(_, _, n) => *n,
        }
    }
}

#[cfg(test)]
impl Reply {
    /// 머리 칸 값
    pub fn field(&self, name: &str) -> Option<&str> {
        self.extra
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }

    /// 보낼 내용 전체
    pub fn bytes(self) -> Vec<u8> {
        use std::io::{Read, Seek};
        match self.body {
            Body::Text(b) => b,
            Body::File(mut f, start, len) => {
                let mut out = vec![];
                f.seek(std::io::SeekFrom::Start(start)).unwrap();
                f.take(len).read_to_end(&mut out).unwrap();
                out
            }
        }
    }
}

/// 요청을 받아 `answer` 의 답을 보낸다. `stop` 이 울리면 듣기를 멈춘다(보내던 답은 끝까지 간다).
/// `answer` 는 파일을 읽어도 되게 따로 떼어 부른다(다른 대화의 진행이 멈추지 않게).
pub async fn run(
    listener: TcpListener,
    stop: Arc<Notify>,
    rules: Rules,
    answer: impl Fn(&Request) -> Reply + Send + Sync + 'static,
) {
    let gate = Arc::new(Semaphore::new(MAX_CONN));
    let site = Arc::new((rules, answer));
    let peers = Peers::default();
    let next = async || {
        let permit = Arc::clone(&gate).acquire_owned().await.ok()?;
        Some((permit, listener.accept().await))
    };
    loop {
        let got = tokio::select! {
            _ = stop.notified() => return,
            got = next() => got,
        };
        match got {
            Some((permit, Ok((sock, from)))) => {
                let Some(peer) = peers.enter(from.ip()) else {
                    continue;
                };
                let site = Arc::clone(&site);
                tokio::spawn(async move {
                    let _ = handle(sock, site).await;
                    drop((permit, peer));
                });
            }
            // 파일 핸들이 모자란 때 등. 바로 다시 받으면 헛돈다
            Some((_, Err(_))) => tokio::time::sleep(Duration::from_millis(50)).await,
            None => return,
        }
    }
}

/// 기기마다 지금 연 연결 수
#[derive(Clone, Default)]
struct Peers(Arc<Mutex<HashMap<IpAddr, usize>>>);

/// 연결 하나의 자리. 버리면 자리가 난다
struct Peer(Peers, IpAddr);

impl Peers {
    fn enter(&self, ip: IpAddr) -> Option<Peer> {
        let mut open = self.0.lock().unwrap();
        let n = open.entry(ip).or_default();
        if *n >= MAX_PEER && !ip.is_loopback() {
            return None;
        }
        *n += 1;
        Some(Peer(self.clone(), ip))
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        let mut open = self.0.0.lock().unwrap();
        if let Some(n) = open.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                open.remove(&self.1);
            }
        }
    }
}

/// 상대가 이미 끊었는지. 바꾸는 요청은 끊긴 뒤에 처리하지 않는다: 휴대폰에는 '보내지 못했어요'가 보였는데
/// 줄 서 있던 '변경 시작'이 나중에 시작되지 않게(이슈 475)
async fn gone(sock: &TcpStream) -> bool {
    let peek = tokio::time::timeout(Duration::from_millis(5), async {
        sock.peek(&mut [0u8; 1]).await
    });
    matches!(peek.await, Ok(Ok(0) | Err(_)))
}

enum Got {
    Request(Request),
    TooBig,
    /// 끊겼거나 읽을 수 없는 요청
    Nothing,
}

async fn read(sock: &mut TcpStream, max_body: usize) -> std::io::Result<Got> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    let mut found: Option<(usize, usize)> = None;
    loop {
        let n = sock.read(&mut chunk).await?;
        if n == 0 {
            return Ok(Got::Nothing);
        }
        buf.extend_from_slice(&chunk[..n]);
        if found.is_none() {
            match buf.windows(4).position(|w| w == b"\r\n\r\n") {
                Some(i) => {
                    let head = String::from_utf8_lossy(&buf[..i]);
                    let len = match field(&head, "content-length") {
                        Some(v) if max_body > 0 => v.parse().unwrap_or(usize::MAX),
                        _ => 0,
                    };
                    if len > max_body {
                        return Ok(Got::TooBig);
                    }
                    found = Some((i, len));
                }
                None if buf.len() > MAX_HEAD => return Ok(Got::Nothing),
                None => {}
            }
        }
        if let Some((i, len)) = found
            && buf.len() >= i + 4 + len
        {
            return Ok(Got::Request(Request {
                head: String::from_utf8_lossy(&buf[..i]).into_owned(),
                body: buf[i + 4..i + 4 + len].to_vec(),
                to: sock.local_addr()?.to_string(),
            }));
        }
    }
}

async fn handle(
    mut sock: TcpStream,
    site: Arc<(Rules, impl Fn(&Request) -> Reply + Send + Sync + 'static)>,
) -> std::io::Result<()> {
    let Ok(got) = tokio::time::timeout(HEAD_WAIT, read(&mut sock, site.0.max_body)).await else {
        return Ok(());
    };
    let (mut reply, head_only) = match got? {
        Got::Nothing => return Ok(()),
        Got::TooBig => (Reply::text(413, crate::tr!("너무 커요.")), false),
        Got::Request(r) => {
            let head_only = r.line().0 == "HEAD";
            if r.line().0 == "POST" && gone(&sock).await {
                return Ok(());
            }
            let site = Arc::clone(&site);
            let reply = tokio::task::spawn_blocking(move || (site.1)(&r))
                .await
                .map_err(std::io::Error::other)?;
            (reply, head_only)
        }
    };
    let always = site.0.always.iter();
    reply.extra.extend(always.map(|(k, v)| (*k, v.to_string())));
    send(&mut sock, reply, head_only, site.0.stall).await
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        206 => "Partial Content",
        301 => "Moved Permanently",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        416 => "Range Not Satisfiable",
        429 => "Too Many Requests",
        _ => "Error",
    }
}

async fn send(
    sock: &mut TcpStream,
    r: Reply,
    head_only: bool,
    stall: Duration,
) -> std::io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n",
        r.status,
        reason(r.status),
        r.kind,
        r.len()
    );
    for (k, v) in &r.extra {
        // 값에 줄바꿈이 섞이면 머리 칸을 지어낼 수 있다
        if !v.contains(['\r', '\n']) {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
    }
    head.push_str("\r\n");
    push(sock, head.as_bytes(), stall).await?;
    if !head_only {
        match r.body {
            Body::Text(b) => {
                for part in b.chunks(CHUNK) {
                    push(sock, part, stall).await?;
                }
            }
            Body::File(file, start, len) => {
                let mut f = tokio::fs::File::from_std(file);
                f.seek(std::io::SeekFrom::Start(start)).await?;
                let mut f = f.take(len);
                let mut buf = vec![0u8; CHUNK];
                while r.alive.as_ref().is_none_or(|ok| ok()) {
                    let n = f.read(&mut buf).await?;
                    if n == 0 {
                        break;
                    }
                    push(sock, &buf[..n], stall).await?;
                }
            }
        }
    }
    sock.shutdown().await
}

async fn push(sock: &mut TcpStream, part: &[u8], stall: Duration) -> std::io::Result<()> {
    tokio::time::timeout(stall, sock.write_all(part))
        .await
        .map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))?
}

/// 연 파일과 그 실제 경로
pub struct Opened {
    pub real: PathBuf,
    pub file: std::fs::File,
    pub len: u64,
}

/// 일반 파일을 먼저 열고, 실제 경로를 구한 뒤, 연 것이 그 경로의 파일인지 본다. 부르는 쪽은 `real` 로 보여 줘도 되는지
/// 정하고 `file` 을 그대로 보낸다. 그래서 확인과 열기 사이에 링크를 바꿔치기해도(보안 검사) 확인하지 않은 파일이 나가지 않는다.
pub fn open_checked(p: &Path) -> Option<Opened> {
    let file = open_plain(p)?;
    let opened = file.metadata().ok()?;
    let real = p.canonicalize().ok()?;
    let meta = std::fs::metadata(&real).ok()?;
    (same_file(&opened, &meta) && opened.is_file()).then(|| Opened {
        real,
        file,
        len: opened.len(),
    })
}

/// 읽기로 연다. Unix 는 기다리지 않음 표식으로 열어, 이름 붙은 파이프 같은 특수 파일에서 멈추지 않는다
/// (일반 파일인지는 연 뒤에 본다).
fn open_plain(p: &Path) -> Option<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(libc::O_NONBLOCK);
    }
    o.open(p).ok()
}

/// 두 정보가 같은 파일인지. Unix 는 장치·파일 번호로 본다. Windows 는 안정된 공개 함수가 없어 크기·고친 시각으로 본다
/// (Windows 에서 링크를 만들려면 관리자 권한이나 개발자 모드가 필요해 바꿔치기 위험이 작다).
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        a.dev() == b.dev() && a.ino() == b.ino()
    }
    #[cfg(not(unix))]
    {
        a.len() == b.len() && a.modified().ok() == b.modified().ok()
    }
}

/// 파일 이름으로 정하는 Content-Type
pub fn kind_of(p: &Path) -> &'static str {
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "txt" | "md" | "csv" => "text/plain; charset=utf-8",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// 주소의 `%XX` 를 푼다. 잘못된 형식이나 UTF-8 이 아니면 None
pub fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = b.get(i + 1..i + 3)?;
            // from_str_radix 는 "+f" 도 받는다
            if !h.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            out.push(u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(max_body: usize) -> Rules {
        Rules {
            max_body,
            stall: STALL,
            always: &[("X-All", "1")],
        }
    }

    #[test]
    fn one_device_cannot_take_every_seat() {
        let peers = Peers::default();
        let ip: IpAddr = "192.168.0.9".parse().unwrap();
        let mut held: Vec<Peer> = (0..MAX_PEER).map(|_| peers.enter(ip).unwrap()).collect();
        assert!(peers.enter(ip).is_none());
        assert!(peers.enter("192.168.0.10".parse().unwrap()).is_some());
        held.pop();
        assert!(peers.enter(ip).is_some(), "끊으면 자리가 난다");
        drop(held);
        assert!(peers.0.lock().unwrap().is_empty(), "다 끊으면 남기지 않음");
        let own: IpAddr = "127.0.0.1".parse().unwrap();
        let _own: Vec<Peer> = (0..MAX_PEER * 2)
            .map(|_| peers.enter(own).unwrap())
            .collect();
    }

    /// 휴대폰이 기다리다 끊은 답은 처리하지 않는다(이슈 475)
    #[tokio::test]
    async fn a_post_from_a_closed_connection_is_dropped() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        let post = "POST / HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}";
        // 서버가 받기 전에 보내고 끊은 것
        let mut left = TcpStream::connect(at).await.unwrap();
        left.write_all(post.as_bytes()).await.unwrap();
        drop(left);
        let mut stays = TcpStream::connect(at).await.unwrap();
        stays.write_all(post.as_bytes()).await.unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let (seen, stop) = (Arc::clone(&hits), Arc::new(Notify::new()));
        tokio::spawn(run(l, Arc::clone(&stop), rules(16), move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
            Reply::text(200, "ok")
        }));
        let mut out = String::new();
        stays.read_to_string(&mut out).await.unwrap();
        assert!(out.starts_with("HTTP/1.1 200"), "{out}");
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        stop.notify_waiters();
    }

    async fn server(max_body: usize) -> (std::net::SocketAddr, Arc<Notify>) {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        let stop = Arc::new(Notify::new());
        tokio::spawn(run(l, Arc::clone(&stop), rules(max_body), |r| {
            let (method, target) = r.line();
            Reply::text(
                200,
                &format!("{method} {target} {}", String::from_utf8_lossy(&r.body)),
            )
            .with("X-Bad", "a\r\nX-Made-Up: 1")
            .with("X-Good", "b")
        }));
        (at, stop)
    }

    async fn ask(at: std::net::SocketAddr, parts: &[&str]) -> String {
        let mut s = TcpStream::connect(at).await.unwrap();
        for p in parts {
            s.write_all(p.as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let mut got = String::new();
        let _ = s.read_to_string(&mut got).await;
        got
    }

    #[tokio::test]
    async fn answers_requests_split_into_pieces() {
        let (at, stop) = server(8).await;
        let got = ask(
            at,
            &["POST /a HTTP/1.1\r\ncontent-LENGTH: 4\r\n", "\r\nab", "cd"],
        )
        .await;
        assert!(got.starts_with("HTTP/1.1 200 OK\r\n") && got.ends_with("POST /a abcd"));
        assert!(got.contains("X-Good: b") && !got.contains("X-Made-Up"));
        let big = ask(at, &["POST /a HTTP/1.1\r\nContent-Length: 9\r\n\r\n"]).await;
        assert!(big.starts_with("HTTP/1.1 413") && big.contains("X-All: 1\r\n"));
        let odd = ask(at, &["POST /a HTTP/1.1\r\nContent-Length: -1\r\n\r\n"]).await;
        assert!(
            odd.starts_with("HTTP/1.1 413"),
            "읽을 수 없는 길이는 받지 않는다"
        );
        let head = ask(at, &["HEAD /a HTTP/1.1\r\n\r\n"]).await;
        assert!(head.contains("Content-Length: 8") && head.ends_with("\r\n\r\n"));
        stop.notify_one();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(TcpStream::connect(at).await.is_err(), "멈추면 듣지 않는다");
    }

    /// 이슈 303: 머리를 조금씩 보내며 붙잡아도 기한이 지나면 끊고, 자리가 다 찼다가도 다시 받는다
    #[tokio::test]
    async fn slow_heads_give_the_seats_back() {
        let (at, _stop) = server(0).await;
        let mut held = vec![];
        for _ in 0..MAX_CONN {
            let mut s = TcpStream::connect(at).await.unwrap();
            s.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
            held.push(s);
        }
        let begun = std::time::Instant::now();
        let got = tokio::time::timeout(HEAD_WAIT * 2, ask(at, &["GET /after HTTP/1.1\r\n\r\n"]))
            .await
            .expect("자리가 다시 나야 해요");
        assert!(got.contains("GET /after"));
        assert!(begun.elapsed() >= HEAD_WAIT - Duration::from_millis(500));
        let mut left = String::new();
        assert_eq!(held[0].read_to_string(&mut left).await.unwrap_or(0), 0);
    }

    /// 보안 리뷰(이슈 430): 보내는 사이 링크를 끄면 남은 조각은 나가지 않는다
    #[tokio::test]
    async fn turning_off_cuts_a_file_midway() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let path = std::env::temp_dir().join(format!("calcifer-cut-{}", uuid::Uuid::new_v4()));
        let size = 64 << 20;
        std::fs::File::create(&path).unwrap().set_len(size).unwrap();
        let on = Arc::new(AtomicBool::new(true));
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        let (file, live) = (path.clone(), Arc::clone(&on));
        tokio::spawn(run(l, Arc::default(), rules(0), move |_| {
            let o = open_checked(&file).unwrap();
            let live = Arc::clone(&live);
            Reply::file(200, "text/plain", o.file, 0, o.len)
                .while_alive(move || live.load(Ordering::Relaxed))
        }));
        let mut s = TcpStream::connect(at).await.unwrap();
        s.write_all(b"GET / HTTP/1.1\r\n\r\n").await.unwrap();
        s.read_exact(&mut [0; 1000]).await.unwrap();
        on.store(false, Ordering::Relaxed);
        let mut left = vec![];
        let _ = s.read_to_end(&mut left).await;
        assert!((left.len() as u64) < size / 2, "{}", left.len());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn opens_only_plain_files() {
        let d = std::env::temp_dir().join(format!("calcifer-serve-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "안녕").unwrap();
        let o = open_checked(&d.join("a.txt")).unwrap();
        assert_eq!((o.len, kind_of(&o.real)), (6, "text/plain; charset=utf-8"));
        assert!(open_checked(&d).is_none() && open_checked(&d.join("없음")).is_none());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(d.join("a.txt"), d.join("b.txt")).unwrap();
            assert!(
                open_checked(&d.join("b.txt"))
                    .unwrap()
                    .real
                    .ends_with("a.txt")
            );
        }
        assert_eq!(decode("%EC%95%B1/a").as_deref(), Some("앱/a"));
        assert!(
            ["%zz", "%E", "%+f", "%FF"]
                .iter()
                .all(|s| decode(s).is_none())
        );
        std::fs::remove_dir_all(&d).unwrap();
    }
}
