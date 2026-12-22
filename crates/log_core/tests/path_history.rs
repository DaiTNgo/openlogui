//! Path History of a Device: what is recorded, the cap, no duplicates, removal,
//! and that it survives a restart and a save but not a Duplicate.
//! Its own test binary: the config folder is per process.

use log_core::device::{Device, Kind, PATH_HISTORY_MAX, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};

#[test]
fn path_history() {
    let root = std::env::temp_dir().join(format!("log_core_path_history_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    // SAFETY: set before anything reads it, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &root) };

    // An SSH Device with no `devices.json` entry, and a serial one.
    let mut servers = ServerStore::default();
    servers.save(Server::new("prod", "10.0.0.9", "ops", AuthMethod::Password)).unwrap();
    servers.save_to(&root.join("servers.json")).unwrap();
    let mut board = Device::new("board", Kind::Serial);
    board.serial_port = "/dev/ttyUSB0".into();
    Store::load().put("", &board).unwrap();

    for name in ["prod", "board"] {
        for path in ["/var/log/", "/srv/", "/var/log/"] {
            Store::load().record_path(name, path).unwrap();
        }
        assert_eq!(Store::load().path_history(name), ["/var/log/", "/srv/"], "newest first, once each");
    }
    Store::load().record_path("prod", "  ").unwrap();
    Store::load().record_path("nobody", "/tmp/").unwrap();
    assert_eq!(Store::load().path_history("prod").len(), 2, "a blank path is not kept");
    assert!(Store::load().path_history("nobody").is_empty());

    for i in 0..PATH_HISTORY_MAX {
        Store::load().record_path("prod", &format!("/p{i}/")).unwrap();
    }
    let kept = Store::load().path_history("prod");
    assert_eq!(kept.len(), PATH_HISTORY_MAX);
    assert_eq!(kept[0], format!("/p{}/", PATH_HISTORY_MAX - 1));
    assert!(!kept.contains(&"/var/log/".to_string()) && !kept.contains(&"/srv/".to_string()), "the oldest went");

    Store::load().forget_path("prod", "/p0/").unwrap();
    let kept = Store::load().path_history("prod");
    assert_eq!(kept.len(), PATH_HISTORY_MAX - 1);
    assert!(!kept.contains(&"/p0/".to_string()));

    // Duplicate, and the Device the Add Device dialog saves from a copy, start with none.
    for name in ["prod", "board"] {
        let copy = Store::load().duplicate(name).unwrap();
        assert!(Store::load().path_history(&copy).is_empty(), "{copy}");
    }

    // A save and a rename keep it; a removed Device takes it along.
    let mut store = Store::load();
    let mut renamed = store.devices().into_iter().find(|d| d.name == "board").unwrap();
    renamed.name = "bench".into();
    store.put("board", &renamed).unwrap();
    assert_eq!(Store::load().path_history("bench"), ["/var/log/", "/srv/"]);
    Store::load().remove("bench").unwrap();
    assert!(Store::load().path_history("bench").is_empty());

    let _ = std::fs::remove_dir_all(&root);
}
