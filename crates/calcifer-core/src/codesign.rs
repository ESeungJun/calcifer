//! 맥 코드 서명 확인(이슈 320): 앱 조작 도우미가 단계를 등록하는 쪽이 진짜 본체인지 본다.
//!
//! 실행 파일 경로는 같은 사용자의 프로그램이 흉내 낼 수 있어, 커널이 준 audit token 으로 프로세스를 집고
//! 그 프로세스의 서명이 도우미와 같은 팀의 본체 식별자인지 본다. audit token 에는 `exec` 할 때마다 바뀌는
//! 번호가 들어 있어, 연결한 뒤 본체로 갈아타거나 끝난 프로세스의 pid 를 다시 받은 것도 갈린다.

use core_foundation::base::{CFType, TCFType, ToVoid};
use core_foundation::data::CFData;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};
use core_foundation::url::CFURL;
use security_framework::os::macos::code_signing::{
    Flags, GuestAttributes, SecCode, SecRequirement, SecStaticCode,
};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;

/// 본체의 번들 ID(`src-tauri/tauri.conf.json` 의 identifier)
pub const HOST_ID: &str = "io.github.eseungjun.calcifer";

/// `<sys/un.h>` 의 LOCAL_PEERTOKEN: 소켓 건너편을 마지막으로 쓴 프로세스의 audit token
const LOCAL_PEERTOKEN: libc::c_int = 0x006;

/// `SecCodeCopySigningInformation` 의 kSecCSSigningInformation: 팀·인증서까지 돌려받는다
const SIGNING_INFORMATION: u32 = 1 << 1;

unsafe extern "C" {
    fn SecCodeCopySigningInformation(
        code: *const libc::c_void,
        flags: u32,
        info: *mut CFDictionaryRef,
    ) -> i32;
    static kSecCodeInfoTeamIdentifier: CFStringRef;
}

/// 프로세스 하나를 가리키는 커널 표(audit token). 같은 pid 라도 `exec` 하면 달라진다
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token([u32; 8]);

impl Token {
    /// 소켓 건너편
    pub fn peer(stream: &UnixStream) -> Option<Token> {
        let mut token = [0u32; 8];
        let size = std::mem::size_of_val(&token) as libc::socklen_t;
        let mut len = size;
        // SAFETY: token 자리와 그 크기를 넘긴다
        let r = unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_LOCAL,
                LOCAL_PEERTOKEN,
                token.as_mut_ptr() as *mut libc::c_void,
                &mut len,
            )
        };
        (r == 0 && len == size).then_some(Token(token))
    }

    fn data(&self) -> CFData {
        let bytes: Vec<u8> = self.0.iter().flat_map(|v| v.to_ne_bytes()).collect();
        CFData::from_buffer(&bytes)
    }
}

/// 본체가 지켜야 하는 서명
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    /// 이 도우미가 팀 서명이 없는 개발 빌드(임시 서명)다. 경로만 본다.
    /// 임시 서명한 도우미에는 출시본에 준 손쉬운 사용·자동화 권한이 이어지지 않는다
    Unsigned,
    /// 같은 팀이 서명한 본체
    Team(String),
}

impl Rule {
    /// 지금 도는 이 프로그램의 서명에서 정한다. 서명을 읽지 못하거나 출시 빌드인데 팀 서명이 없으면 오류
    /// (경로만 보는 쪽으로 낮추지 않는다)
    pub fn of_self() -> Result<Rule, String> {
        Self::settle(Self::read_self()?, cfg!(debug_assertions))
    }

    fn settle(rule: Rule, debug_build: bool) -> Result<Rule, String> {
        if rule == Rule::Unsigned && !debug_build {
            return Err(crate::tr!("앱 조작 도우미의 서명을 확인하지 못했어요.").into());
        }
        Ok(rule)
    }

    fn read_self() -> Result<Rule, String> {
        let me = SecCode::for_self(Flags::NONE).map_err(|e| e.to_string())?;
        let mut info: CFDictionaryRef = std::ptr::null();
        // SAFETY: me 가 살아 있는 동안 부르고, 돌려받은 사전은 아래에서 소유권을 받는다
        let r = unsafe {
            SecCodeCopySigningInformation(
                me.as_concrete_TypeRef() as *const libc::c_void,
                SIGNING_INFORMATION,
                &mut info,
            )
        };
        if r != 0 || info.is_null() {
            return Err(format!("SecCodeCopySigningInformation {r}"));
        }
        // SAFETY: Copy 규칙으로 받은 사전이라 소유권이 우리에게 있다
        let info: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_create_rule(info) };
        // SAFETY: Security 프레임워크가 끝까지 들고 있는 상수
        let key = unsafe { CFString::wrap_under_get_rule(kSecCodeInfoTeamIdentifier) };
        match info.find(key.to_void() as CFStringRef) {
            None => Ok(Rule::Unsigned),
            Some(team) => {
                let team = team
                    .downcast::<CFString>()
                    .map(|t| t.to_string())
                    .filter(|t| team_ok(t))
                    .ok_or("TeamIdentifier")?;
                // 위의 정보는 디스크의 파일에서 온다. 뜬 뒤 파일을 바꿔 두어 다른 팀을 읽게 하지 못하도록,
                // 지금 도는 프로그램이 정말 그 팀의 서명인지 커널이 아는 것과 견준다
                let mine: SecRequirement = team_requirement(&team)
                    .parse()
                    .map_err(|e: security_framework::base::Error| e.to_string())?;
                me.check_validity(Flags::NONE, &mine)
                    .map_err(|e| e.to_string())?;
                Ok(Rule::Team(team))
            }
        }
    }

    fn requirement(&self) -> Option<Result<SecRequirement, String>> {
        let Rule::Team(team) = self else { return None };
        Some(
            host_requirement(team)
                .parse()
                .map_err(|e: security_framework::base::Error| e.to_string()),
        )
    }

    /// 이 프로세스가 본체인지. 그 사이 `exec` 했거나 끝난 프로세스면 거절
    pub fn allows(&self, token: &Token) -> bool {
        let Some(req) = self.requirement() else {
            return true;
        };
        let mut who = GuestAttributes::new();
        who.set_audit_token(token.data().as_concrete_TypeRef());
        let checked = req.and_then(|req| {
            SecCode::copy_guest_with_attribues(None, &who, Flags::NONE)
                .and_then(|code| code.check_validity(Flags::NONE, &req))
                .map_err(|e| e.to_string())
        });
        checked.is_ok()
    }

    /// 이 앱 묶음의 본체 실행 파일이 그대로인지. 자원까지는 보지 않는다(뜰 때마다 보므로 빨라야 한다)
    pub fn allows_bundle(&self, app: &Path) -> bool {
        let Some(req) = self.requirement() else {
            return true;
        };
        let Some(url) = CFURL::from_path(app, true) else {
            return false;
        };
        let checked = req.and_then(|req| {
            SecStaticCode::from_path(&url, Flags::NONE)
                .and_then(|code| code.check_validity(Flags::DO_NOT_VALIDATE_RESOURCES, &req))
                .map_err(|e| e.to_string())
        });
        checked.is_ok()
    }
}

/// 애플이 내준 인증서로 이 팀이 서명함
fn team_requirement(team: &str) -> String {
    format!("anchor apple generic and certificate leaf[subject.OU] = \"{team}\"")
}

fn host_requirement(team: &str) -> String {
    format!("{} and identifier \"{HOST_ID}\"", team_requirement(team))
}

/// Team ID 모양(요구 조건 글에 그대로 넣으므로 글자·숫자만)
fn team_ok(team: &str) -> bool {
    team.len() == 10 && team.bytes().all(|b| b.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 본체_식별자는_앱_설정과_같다() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../../../src-tauri/tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"], HOST_ID);
    }

    #[test]
    fn 팀이_있으면_본체_서명만_통과한다() {
        let (a, _b) = UnixStream::pair().unwrap();
        let me = Token::peer(&a).expect("건너편 표");
        // 시험 프로그램은 임시 서명이라 팀이 없다
        assert_eq!(Rule::of_self(), Ok(Rule::Unsigned));
        assert!(Rule::Unsigned.allows(&me));
        // 출시 빌드는 팀 서명이 없으면 경로만 보지 않고 멈춘다
        assert!(Rule::settle(Rule::Unsigned, false).is_err());
        assert!(Rule::settle(Rule::Team("ABCDE12345".into()), false).is_ok());
        let team = Rule::Team("ABCDE12345".into());
        assert!(!team.allows(&me));
        // 애플이 서명한 것도 본체는 아니다
        assert!(!team.allows_bundle(Path::new("/System/Applications/Calculator.app")));
        assert!(!team.allows_bundle(Path::new("/없는/곳.app")));
        assert!(
            host_requirement("ABCDE12345")
                .parse::<SecRequirement>()
                .is_ok()
        );
        assert!(team_ok("ABCDE12345") && !team_ok("ABC\" or true") && !team_ok(""));
    }
}
