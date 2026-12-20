//! Save keeps every Server field the SSH form does not show (ssh-route-and-tunnels 2.3): a Device
//! opened and saved with no edit leaves its Server as it was, and an imported `IdentityAgent`
//! survives a tag edit. Its own test binary: the config folder is per process.

use log_core::remote::server::{AgentSocket, AuthMethod, Origin, Server, ServerStore};
use log_core::device::Store;

#[test]
fn save_with_no_edit_changes_nothing_and_a_tag_edit_keeps_the_agent() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_device_save_keeps_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before anything reads it, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };

    let mut servers = ServerStore::default();
    let mut imported = Server::new(
        "web1",
        "web1.lan",
        "ops",
        AuthMethod::Agent { socket: AgentSocket::Path("/tmp/1password/agent.sock".into()), preferred_key: Some("SHA256:abc".into()) },
    );
    imported.origin = Some(Origin::SshConfig { alias: "web1".into() });
    imported.remember_secret = true;
    imported.keepalive_interval_secs = 15;
    imported.keepalive_max_missed = 4;
    imported.port = 2222;
    imported.tags = vec!["prod".into()];
    servers.save(imported).unwrap();
    let mut keyed = Server::new("db", "db.lan", "dba", AuthMethod::Key { path: "/home/u/.ssh/id_ed25519".into() });
    keyed.needs_sign_in_prompt = true;
    servers.save(keyed).unwrap();
    servers.save(Server::new("pw", "pw.lan", "root", AuthMethod::KeyboardInteractive)).unwrap();
    servers.save(Server::new("sock", "s.lan", "u", AuthMethod::Agent { socket: AgentSocket::Secretive, preferred_key: None })).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();

    let before = ServerStore::load(&root.join("cfg/servers.json")).servers;
    let mut store = Store::load();

    // Every Device opened and saved with no edit: every Server field is as it was.
    for d in store.devices() {
        store.put(&d.name.clone(), &d).unwrap();
    }
    let after = ServerStore::load(&root.join("cfg/servers.json")).servers;
    assert_eq!(before.len(), after.len());
    for b in &before {
        let a = after.iter().find(|s| s.name == b.name).unwrap_or_else(|| panic!("{} vanished", b.name));
        assert_eq!(a, b, "{} changed by Save with no edit", b.name);
    }

    // A tag edit keeps the socket, the preferred key and the keepalive an import set.
    let mut d = store.devices().into_iter().find(|d| d.name == "web1").unwrap();
    d.tags.push("edge".into());
    store.put("web1", &d).unwrap();
    let web1 = ServerStore::load(&root.join("cfg/servers.json")).servers.into_iter().find(|s| s.name == "web1").unwrap();
    assert_eq!(web1.auth, AuthMethod::Agent { socket: AgentSocket::Path("/tmp/1password/agent.sock".into()), preferred_key: Some("SHA256:abc".into()) });
    assert_eq!((web1.keepalive_interval_secs, web1.keepalive_max_missed), (15, 4));
    assert_eq!(web1.tags, vec!["prod".to_string(), "edge".to_string()]);
    assert!(web1.remember_secret && web1.origin.is_some());

    // Each Route round-trips through the form's Device: Direct, Jump Server, Proxy, Proxy command;
    // choosing one drops the draft of another.
    use log_core::remote::server::{ProxyKind, ProxySpec, Route};
    use log_core::device::{Device, Kind, RouteChoice};
    let mut d = Device::new("routed", Kind::Ssh);
    d.host = "10.0.1.9".into();
    d.user = "ops".into();
    let saved = |store: &Store| store.devices().into_iter().find(|d| d.name == "routed").unwrap();

    d.set_route(RouteChoice::Command);
    d.command = Some("ssh -W %h:%p gw.corp".into());
    store.put("", &d).unwrap();
    let back = saved(&store);
    assert_eq!((back.route_choice(), back.command.as_deref(), back.jump.clone()), (RouteChoice::Command, Some("ssh -W %h:%p gw.corp"), None));

    let mut d = back;
    d.set_route(RouteChoice::Proxy);
    assert_eq!((d.command.clone(), d.proxy.as_ref().map(|p| p.port)), (None, Some(1080)), "choosing Proxy drops the command draft");
    d.proxy = Some(ProxySpec { kind: ProxyKind::Http, host: "proxy.corp".into(), port: 8080, user: "bob".into() });
    store.put("routed", &d).unwrap();
    let back = saved(&store);
    assert_eq!(back.route_choice(), RouteChoice::Proxy);
    assert_eq!(back.proxy, d.proxy);
    let file = ServerStore::load(&root.join("cfg/servers.json"));
    assert!(matches!(file.by_name("routed").unwrap().route, Route::Proxy(_)));
    assert!(root.join("cfg/servers.v2.json").exists(), "the old file was kept before the first Proxy was written");

    let mut d = back;
    d.set_route(RouteChoice::Jump);
    assert_eq!(store.put("routed", &d).unwrap_err(), "Choose a Jump Server", "chosen, none picked");
    d.jump = Some("web1".into());
    store.put("routed", &d).unwrap();
    let back = saved(&store);
    assert_eq!((back.route_choice(), back.jump.as_deref(), back.proxy.is_none()), (RouteChoice::Jump, Some("web1"), true));

    let mut d = back;
    d.set_route(RouteChoice::Direct);
    store.put("routed", &d).unwrap();
    let file = ServerStore::load(&root.join("cfg/servers.json"));
    let routed = file.by_name("routed").unwrap();
    assert_eq!((routed.route.clone(), routed.jump_server_id.clone()), (Route::Direct, None));

    d.set_route(RouteChoice::Command);
    d.command = Some("nc %h %x".into());
    assert_eq!(store.put("routed", &d).unwrap_err(), "Unknown token %x");
    let _ = std::fs::remove_dir_all(&root);
}
