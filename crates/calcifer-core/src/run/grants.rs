//! 요청에 붙일 도구 연결·웹사이트·컴퓨터 앱 허락(이슈 422).
//! 보낼 때의 허락을 요청에 함께 담아 두고, 맡겨 둔 요청은 꺼낼 때 지금 허락과 겹치는 것만 남긴다.
//! 실행 인자(`LinkSet`)만 담으면 무엇을 허락한 것인지 알 수 없어 다시 좁힐 수 없다.

use super::LinkSet;
use crate::connections::{self, Book, Connection, Tool};
use crate::desktop::{self, App};
use crate::engine::ServiceId;
use crate::{browse, desktop_helper, mcpprobe, policy};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// 어느 한때의 허락. 비어 있으면 아무 연결도 붙이지 않는다
#[derive(Clone, Debug, Default)]
pub struct Grants {
    items: Vec<Connection>,
    /// 대신 조작을 허락한 사이트(이슈 148). `browse::sites` 를 거친 주소
    sites: Vec<String>,
    /// 대신 조작을 허락한 컴퓨터 앱(이슈 256)
    apps: Vec<App>,
}

/// 앱 조작 연결을 띄울 도우미 실행 파일(이슈 297). 빌드에 도우미가 없으면 조작 연결을 만들지 않는다
fn helper() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|e| desktop_helper::helper(&e))
}

impl Grants {
    /// 지금 설정의 허락. `prefs` 는 ui.json 의 값
    pub fn now(base: &Path, prefs: &Map<String, Value>) -> Self {
        // 관리자 정책이 도구 연결을 막으면 아무 연결도 넘기지 않는다(이슈 232). 사이트·앱 조작도 마찬가지
        if !policy::current().links_ok() {
            return Self::default();
        }
        let apps = match helper() {
            Some(_) if desktop::supported() => {
                desktop::apps(&desktop::saved(prefs.get("desktop_apps")))
            }
            _ => vec![],
        };
        let sites: Vec<String> = prefs
            .get("browse_sites")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        Self::of(
            Book::open(base.join("connections.json")).items,
            &sites,
            apps,
        )
    }

    fn of(mut items: Vec<Connection>, sites: &[String], apps: Vec<App>) -> Self {
        // 같은 이름(browser)의 사용자 연결이 있으면 그것을 쓴다
        let sites = if items.iter().any(|i| i.name == browse::NAME) {
            vec![]
        } else {
            browse::sites(sites)
        };
        // 같은 이름(desktop)의 사용자 연결은 뺀다: '허락한 앱을 조작하는 중' 띠가 허락 목록 없는 연결에 붙지 않게
        if !apps.is_empty() {
            items.retain(|i| i.name != desktop::NAME);
        }
        Self { items, sites, apps }
    }

    /// 두 허락에 모두 있는 것만. 맡긴 뒤 끈 것은 빠지고 새로 켠 것은 붙지 않는다
    pub fn narrow(&self, now: &Self) -> Self {
        Self {
            items: self
                .items
                .iter()
                .filter_map(|old| {
                    let new = now.items.iter().find(|n| n.name == old.name)?;
                    both(old, new)
                })
                .collect(),
            sites: self
                .sites
                .iter()
                .filter(|s| now.sites.contains(s))
                .cloned()
                .collect(),
            apps: self
                .apps
                .iter()
                .filter_map(|old| {
                    let new = now
                        .apps
                        .iter()
                        .find(|n| n.bundle.eq_ignore_ascii_case(&old.bundle))?;
                    Some(App {
                        read_ask: old.read_ask || new.read_ask,
                        ..new.clone()
                    })
                })
                .collect(),
        }
    }

    /// 단계에 넘길 연결 묶음(읽기 단계, 쓰기 단계)
    pub fn links(&self, service: ServiceId, base: &Path) -> (LinkSet, LinkSet) {
        let mut items = self.items.clone();
        // 웹사이트 대신 조작(이슈 148): 허락한 사이트가 있으면 앱이 만든 브라우저 연결을 더한다
        items.extend(browse::connection(&self.sites, &base.join("browser")));
        // 컴퓨터 앱 대신 조작(이슈 256): 질문 단계와 확인 뒤 단계의 연결이 다르다.
        // '읽기도 확인 받기'를 켠 앱은 질문 단계에 넘기지 않는다(이슈 298)
        let exe = helper().filter(|_| !self.apps.is_empty());
        let desk = |write: bool| {
            exe.as_ref()
                .and_then(|e| desktop::connection(&self.apps, e, write))
        };
        // 쓰기 단계 연결에는 요청마다 새 단계 표를 붙인다(이슈 310). 엔진이 그 단계 동안만 도우미에 등록한다
        let stage = desktop::stage_token();
        let (desk_read, desk_write) = (
            desk(false),
            desk(true).map(|c| desktop::with_stage(c, &stage)),
        );
        // 조작 연결도 프로그램 경로 찾기에 넣는다
        let mut found = items.clone();
        found.extend(desk_write.clone());
        let paths: Vec<PathBuf> = connections::commands(&found)
            .iter()
            .filter_map(|c| mcpprobe::find_program(c))
            .filter_map(|p| p.parent().map(Path::to_path_buf))
            .collect();
        let make = |write: bool| {
            let mut staged = items.clone();
            staged.extend(if write { &desk_write } else { &desk_read }.clone());
            let usable: Vec<Connection> = connections::usable(&staged, write)
                .into_iter()
                .cloned()
                .collect();
            let (args, env) = match service {
                ServiceId::Claude => connections::for_claude(&usable, write),
                ServiceId::Codex => connections::for_codex(&usable, write),
                // Gemini CLI 에는 아직 연결 도구를 붙이지 않는다(#253, 실행 인자가 연결을 모두 끔)
                ServiceId::Gemini => (vec![], vec![]),
            };
            LinkSet {
                asks: match service {
                    _ if !write || args.is_empty() => vec![],
                    ServiceId::Codex => connections::codex_links(&usable, write)
                        .into_iter()
                        .filter_map(Connection::asks)
                        .collect(),
                    _ => usable.iter().filter_map(Connection::asks).collect(),
                },
                args,
                env,
                paths: if usable.is_empty() {
                    vec![]
                } else {
                    paths.clone()
                },
                // 조작 연결이 실제로 이 단계에 붙을 때만(정책·승인으로 빠지면 등록하지 않는다)
                desktop_stage: desk_write
                    .as_ref()
                    .filter(|_| write && usable.iter().any(|c| c.name == desktop::NAME))
                    .map(|c| (stage.clone(), desktop::bundles_of(c))),
            }
        };
        (make(false), make(true))
    }
}

/// 같은 이름의 두 연결에서 둘 다 허락한 만큼만. 맡길 때 쓸 수 없던 연결이거나 가리키는 곳
/// (프로그램·인자·주소·열쇠 아닌 값)이 달라졌으면 None. 열쇠 값은 지금 것을 쓴다(만료된 열쇠를 바꾼 경우)
fn both(old: &Connection, new: &Connection) -> Option<Connection> {
    let one = std::slice::from_ref(old);
    let was =
        !connections::usable(one, false).is_empty() || !connections::usable(one, true).is_empty();
    let same = old.command == new.command
        && old.args == new.args
        && old.url == new.url
        && old.transport == new.transport
        && old.same_values(new);
    if !was || !same {
        return None;
    }
    // 도구마다 더 좁은 쪽. 한쪽에만 있는 도구는 다른 쪽이 몰랐던 것이라 그냥 쓰지 않는다
    let mut c = new.clone();
    for t in &old.tools {
        if !c.tools.iter().any(|n| n.name == t.name) {
            c.tools.push(t.clone());
        }
    }
    for t in &c.tools {
        let mode = [old, new]
            .into_iter()
            .map(|side| mode_in(side, t))
            .min_by_key(|m| ["block", "ask", "auto"].iter().position(|x| x == m))
            .unwrap_or("block");
        c.policy.insert(t.name.clone(), mode.into());
    }
    Some(c)
}

/// 그때 이 도구를 어떻게 쓸 수 있었는지. 모르던 도구는 막은 도구가 있으면 허용 목록 밖(막힘), 없으면 확인한 뒤에만
fn mode_in(c: &Connection, tool: &Tool) -> &'static str {
    match c.tools.iter().find(|t| t.name == tool.name) {
        Some(t) => c.mode(t),
        None if c.write_tools().is_some() => "block",
        None => "ask",
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn link(name: &str, tools: &[(&str, &str)]) -> Connection {
        Connection {
            name: name.into(),
            url: format!("https://{name}.example.com/mcp"),
            tools: tools
                .iter()
                .map(|(n, _)| Tool::new(*n, "", false))
                .collect(),
            policy: tools
                .iter()
                .map(|(n, m)| (n.to_string(), m.to_string()))
                .collect(),
            ..Connection::default()
        }
    }

    fn app(bundle: &str, read_ask: bool) -> App {
        App {
            name: bundle.into(),
            bundle: bundle.into(),
            read_ask,
        }
    }

    fn sites(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn keeps_only_what_both_sides_allow() {
        let off = |mut c: Connection| {
            c.enabled = false;
            c
        };
        let old = Grants::of(
            vec![
                link("kept", &[("find", "auto")]),
                link("turned_off", &[("find", "auto")]),
                link("removed", &[("find", "auto")]),
                off(link("was_off", &[("find", "auto")])),
            ],
            &sites(&["naver.com", "daum.net"]),
            vec![app("com.a.one", false), app("com.a.two", false)],
        );
        let now = Grants::of(
            vec![
                link("kept", &[("find", "auto")]),
                off(link("turned_off", &[("find", "auto")])),
                link("was_off", &[("find", "auto")]),
                link("brand_new", &[("find", "auto")]),
            ],
            &sites(&["daum.net", "google.com"]),
            vec![app("com.A.one", true), app("com.a.three", false)],
        );
        let g = old.narrow(&now);
        let (read, write) = g.links(ServiceId::Claude, Path::new("/x"));
        for set in [read, write] {
            let args = set.args.join(" ") + &format!("{:?}", set.env);
            assert!(args.contains("kept"), "{args}");
            for gone in ["turned_off", "removed", "was_off", "brand_new"] {
                assert!(!args.contains(gone), "{gone}: {args}");
            }
        }
        assert_eq!(g.sites, ["https://daum.net"]);
        assert_eq!(g.apps.len(), 1);
        assert!(g.apps[0].read_ask, "나중에 켠 '읽기도 확인 받기'를 따른다");
        assert!(now.narrow(&old).apps[0].read_ask, "맡길 때 켠 것도 남는다");
    }

    #[test]
    fn tool_modes_take_the_narrower_side() {
        let old = link(
            "a",
            &[
                ("x", "auto"),
                ("y", "ask"),
                ("z", "block"),
                ("gone", "auto"),
            ],
        );
        let new = link(
            "a",
            &[
                ("x", "ask"),
                ("y", "auto"),
                ("z", "auto"),
                ("added", "auto"),
            ],
        );
        let c = both(&old, &new).unwrap();
        let mode = |n: &str| c.policy[n].as_str();
        assert_eq!((mode("x"), mode("y"), mode("z")), ("ask", "ask", "block"));
        assert_eq!(mode("added"), "block", "맡길 때 허용 목록에 없던 도구");
        assert_eq!(mode("gone"), "ask");
        // 막은 도구가 없던 연결에 새로 생긴 도구는 확인한 뒤에만
        let c = both(
            &link("a", &[("x", "auto")]),
            &link("a", &[("x", "auto"), ("n", "auto")]),
        );
        assert_eq!(c.unwrap().policy["n"], "ask");
    }

    #[test]
    fn changed_target_is_dropped_but_new_key_value_is_used() {
        let with_key = |v: &str| Connection {
            headers: vec![("Authorization".into(), v.into())],
            ..link("a", &[("x", "auto")])
        };
        let c = both(&with_key("old"), &with_key("new")).unwrap();
        assert_eq!(c.headers[0].1, "new");
        let moved = Connection {
            url: "https://other.example.com/mcp".into(),
            ..with_key("old")
        };
        assert!(both(&with_key("old"), &moved).is_none());
        let dir = |v: &str| Connection {
            env: vec![("ALLOWED_DIR".into(), v.into())],
            ..link("a", &[("x", "auto")])
        };
        assert!(both(&dir("/a"), &dir("/a")).is_some());
        assert!(both(&dir("/a"), &dir("/")).is_none(), "열쇠가 아닌 값");
    }

    /// 이름이 겹쳐 가려졌던 사이트·연결이 가리던 것을 끄면서 새로 붙지 않는다
    #[test]
    fn hidden_by_name_does_not_appear_later() {
        let old = Grants::of(
            vec![link("browser", &[("x", "auto")])],
            &sites(&["naver.com"]),
            vec![],
        );
        let now = Grants::of(vec![], &sites(&["naver.com"]), vec![]);
        let g = old.narrow(&now);
        assert!(g.sites.is_empty() && g.items.is_empty());
        let mine = || vec![link("desktop", &[("x", "auto")])];
        let old = Grants::of(mine(), &[], vec![app("com.a.one", false)]);
        let g = old.narrow(&Grants::of(mine(), &[], vec![]));
        assert!(g.apps.is_empty() && g.items.is_empty());
    }
}
