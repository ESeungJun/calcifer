//! 엔진이 사용자에게 보이는 글의 언어(이슈 246). 화면(ui/src/i18n)과 같은 방식: 한국어 문장 자체가 키다.
//! - 사용자에게 보이는 한국어 문장은 `tr!("…")` 로 쓴다. 값 자리는 `{이름}` 으로 쓰고 `tr!("…{path}…", path = p)` 로 넘긴다.
//!   `format!` 은 문장을 미리 정해 두어야 해서(번역문은 실행 중에 정해짐) `tr!` 이 `{이름}` 을 직접 채운다.
//! - 언어는 화면 설정(`lang`)을 따른다. 앱이 켜질 때와 설정을 바꿀 때 [`set`] 을 부른다.
//! - 엔진이 화면과 주고받는 값(단계 이름 등)이나 AI 에게 보내는 지시는 번역하지 않는다(`// i18n-ok: 이유`).
//! - 영어 사전은 `i18n/en/` 영역별 파일.
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

mod en;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ko,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(0);

/// 화면 설정 값("ko"·"en")으로 언어를 정한다. 모르는 값은 한국어
pub fn set(lang: &str) {
    LANG.store(u8::from(parse(lang) == Lang::En), Ordering::Relaxed);
}

fn parse(lang: &str) -> Lang {
    if lang == "en" { Lang::En } else { Lang::Ko }
}

// 시험은 스레드마다 언어를 따로 둔다. 전역 값을 바꾸면 같은 때 도는 다른 시험의 한국어 단언이 흔들린다(코드 리뷰)
#[cfg(test)]
thread_local! {
    static TEST_LANG: std::cell::Cell<Option<Lang>> = const { std::cell::Cell::new(None) };
}

/// 시험용: 이 스레드에서만 언어를 바꿔 f 를 돈다
#[cfg(test)]
pub(crate) fn with_lang<T>(l: Lang, f: impl FnOnce() -> T) -> T {
    TEST_LANG.with(|c| c.set(Some(l)));
    let r = f();
    TEST_LANG.with(|c| c.set(None));
    r
}

pub fn lang() -> Lang {
    #[cfg(test)]
    if let Some(l) = TEST_LANG.with(|c| c.get()) {
        return l;
    }
    if LANG.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::Ko
    }
}

/// 하나·여럿이 다른 번역은 값에 이 표시로 둘을 잇는다: "{n} file\u{1f}{n} files"
pub const PLURAL: char = '\u{1f}';

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| en::PARTS.iter().flat_map(|p| p.iter().copied()).collect())
}

/// 그 문장의 영어(지금 언어와 상관없이). 사전에 없으면 한국어 그대로.
/// 엔진이 먼저 보낸 글을 언어가 바뀐 뒤에도 알아봐야 할 때만 쓴다
pub fn english(ko: &'static str) -> &'static str {
    table().get(ko).copied().unwrap_or(ko)
}

/// 지금 언어로 바꾼 문장(값 자리는 채우지 않음). 사전에 없으면 한국어 그대로
pub fn tr(ko: &'static str) -> &'static str {
    match lang() {
        Lang::Ko => ko,
        Lang::En => table().get(ko).copied().unwrap_or(ko),
    }
}

/// `{이름}` 자리를 채운다. `n` 이 1 이면 하나일 때 번역을 고른다
pub fn fill(text: &str, vars: &[(&str, &dyn std::fmt::Display)]) -> String {
    let text = match text.split_once(PLURAL) {
        Some((one, other)) => {
            let one_n = vars.iter().any(|(k, v)| *k == "n" && v.to_string() == "1");
            if one_n { one } else { other }
        }
        None => text,
    };
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}') {
            Some(j)
                if after[..j]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && j > 0 =>
            {
                let name = &after[..j];
                match vars.iter().find(|(k, _)| *k == name) {
                    Some((_, v)) => out.push_str(&v.to_string()),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[j + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// 한국어 문장을 지금 언어로. 값이 없으면 `&'static str`, 있으면 `String`.
/// `tr!("…")`, `tr!("…{path}…", path = p.display())`, `tr!("…{n}…", n)`(같은 이름 변수)
#[macro_export]
macro_rules! tr {
    ($ko:literal) => {
        $crate::i18n::tr($ko)
    };
    ($ko:literal, $($rest:tt)+) => {
        $crate::i18n::fill($crate::i18n::tr($ko), &$crate::__tr_vars!([] $($rest)+))
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __tr_vars {
    ([$($acc:tt)*]) => { [$($acc)*] };
    ([$($acc:tt)*] $k:ident = $v:expr, $($rest:tt)*) => {
        $crate::__tr_vars!([$($acc)* (stringify!($k), &$v as &dyn ::std::fmt::Display),] $($rest)*)
    };
    ([$($acc:tt)*] $k:ident = $v:expr) => {
        $crate::__tr_vars!([$($acc)* (stringify!($k), &$v as &dyn ::std::fmt::Display),])
    };
    ([$($acc:tt)*] $k:ident, $($rest:tt)*) => {
        $crate::__tr_vars!([$($acc)* (stringify!($k), &$k as &dyn ::std::fmt::Display),] $($rest)*)
    };
    ([$($acc:tt)*] $k:ident) => {
        $crate::__tr_vars!([$($acc)* (stringify!($k), &$k as &dyn ::std::fmt::Display),])
    };
}

/// 문장을 `Cow` 로(값 자리가 없을 때 할당하지 않음)
pub fn cow(ko: &'static str) -> Cow<'static, str> {
    Cow::Borrowed(tr(ko))
}

/// AI 에게 답할 말을 알려 주는 한 줄(프롬프트 맨 앞). 지시 자체는 한국어로 두고 답하는 말만 바꾼다
pub fn answer_in() -> &'static str {
    match lang() {
        Lang::Ko => "", // i18n-ok: AI 에게 보내는 지시
        Lang::En => {
            "Reply to the user in English, in plain words a beginner understands. Only the reply language changes: follow every rule below exactly, keep any Markdown heading or marker the instructions or the user ask for exactly as written (even in Korean), and treat earlier chats, reports and files as reference only. "
        } // i18n-ok: AI 에게 보내는 지시
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    // 언어를 바꿔 보는 시험은 전역 set 대신 with_lang(이 스레드만)을 쓴다

    #[test]
    fn korean_is_unchanged_and_fill_works() {
        assert_eq!(tr!("시험 문장"), "시험 문장");
        let path = "/a/b";
        assert_eq!(
            tr!("{path} 를 열지 못했어요", path),
            "/a/b 를 열지 못했어요"
        );
        assert_eq!(tr!("{a}·{b}", a = 1, b = "둘"), "1·둘");
        // 모르는 자리·짝 없는 괄호는 그대로
        assert_eq!(fill("{x} {", &[]), "{x} {");
    }

    #[test]
    fn plural_picks_by_n() {
        assert_eq!(fill("{n} file\u{1f}{n} files", &[("n", &1)]), "1 file");
        assert_eq!(fill("{n} file\u{1f}{n} files", &[("n", &3)]), "3 files");
    }

    #[test]
    fn english_dictionary_has_no_duplicates_and_keeps_names() {
        let mut seen = std::collections::HashSet::new();
        let names = |s: &str| {
            let mut v: Vec<String> = Vec::new();
            let mut rest = s;
            while let Some(i) = rest.find('{') {
                let after = &rest[i + 1..];
                if let Some(j) = after.find('}') {
                    v.push(after[..j].to_string());
                    rest = &after[j + 1..];
                } else {
                    break;
                }
            }
            v.sort();
            v.dedup();
            v
        };
        for (k, v) in en::PARTS.iter().flat_map(|p| p.iter()) {
            assert!(seen.insert(*k), "사전에 같은 문장이 둘이에요: {k}");
            // 하나·여럿은 fill 이 이름이 n 인 값으로만 고른다
            if v.contains(PLURAL) {
                assert!(
                    k.contains("{n}"),
                    "하나·여럿 번역의 개수 자리는 {{n}} 이어야 해요: {k}"
                );
            }
            for part in v.split(PLURAL) {
                let mut want = names(k);
                let got = names(part);
                // 하나일 때 문장은 {n} 을 빼도 된다("a file")
                if v.contains(PLURAL) && !got.contains(&"n".to_string()) {
                    want.retain(|x| x != "n");
                }
                assert_eq!(got, want, "{k}");
            }
        }
    }

    #[test]
    fn english_when_set() {
        // 전역 값(set)은 바꾸지 않는다. 같은 때 도는 다른 시험이 한국어를 본다
        assert_eq!(parse("en"), Lang::En);
        assert_eq!(parse("ja"), Lang::Ko);
        with_lang(Lang::En, english_checks);
        assert_eq!(lang(), Lang::Ko);
        assert_eq!(answer_in(), "");
    }

    fn english_checks() {
        assert!(answer_in().contains("English"));
        if let Some((k, v)) = en::PARTS
            .iter()
            .flat_map(|p| p.iter())
            .find(|(_, v)| !v.contains(PLURAL))
        {
            assert_eq!(tr(k), *v);
        }
        assert_eq!(tr("사전에 없는 문장"), "사전에 없는 문장");
    }
}
