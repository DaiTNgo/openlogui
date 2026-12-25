//! What the app's `Remote` can do for a Device of each Connection Type, and that an SSH Device's
//! calls reach the SSH code. No network. Its own test binary: the config folder is per process.

use log_core::device::{Device, Kind, Remote, Router};
use log_core::remote::{Gate, MemorySecrets};
use std::sync::Arc;

#[test]
fn each_type_has_its_parts_and_home_dir_reaches_ssh() {
    let root = tempfile::tempdir().unwrap();
    // SAFETY: set before anything reads it, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.path()) };
    let router = Router::guarded(Arc::new(MemorySecrets::default()), Gate::default());

    for kind in Kind::ALL {
        let d = Device::new("lab", kind);
        let has = [
            router.connection(&d).is_some(),
            router.files(&d).is_some(),
            router.commands(&d).is_some(),
            router.follows(&d).is_some(),
            router.forwards(&d).is_some(),
            router.android(&d).is_some(),
        ];
        let wanted = match kind {
            Kind::Ssh => [true, true, true, true, true, false],
            Kind::Adb => [true, true, true, true, false, true],
            Kind::Serial | Kind::Telnet | Kind::Browser => [false; 6],
        };
        assert_eq!(has, wanted, "{kind:?}");
        // The rules the screens ask before there is a connection say the same.
        assert_eq!((kind.has_files(), kind.runs_commands(), kind.has_shell()), (wanted[1], wanted[2], wanted[2]), "{kind:?}");
    }
    assert!(router.adb_servers().is_some());

    // Not saved, so with no Server: the SSH code's own words, before any connection.
    let ssh = Device::new("lab", Kind::Ssh);
    assert_eq!(router.files(&ssh).unwrap().home_dir(&ssh), Err("Not an SSH Device".to_string()));
    // A phone has no home folder to ask for.
    let adb = Device::new("phone", Kind::Adb);
    assert_eq!(router.files(&adb).unwrap().home_dir(&adb), Err("phone does not say where home is".to_string()));

    // The words of a type that cannot.
    let remote: Arc<dyn Remote> = Arc::new(router);
    let board = Device::new("board", Kind::Serial);
    assert_eq!(remote.need_files(&board).err().as_deref(), Some("board is a Serial Device: reading it is not built yet"));
    assert_eq!(remote.need_connection(&board).err().as_deref(), Some("board is a Serial Device: reading it is not built yet"));
    assert_eq!(remote.need_commands(&board).err().as_deref(), Some("board cannot run commands"));
    assert_eq!(remote.need_follows(&board).err().as_deref(), Some("This Device cannot follow files"));
    assert_eq!(remote.need_forwards(&board).err().as_deref(), Some("Port forwards are for SSH Devices"));
    assert_eq!(remote.need_android(&board, "cannot install apps").err().as_deref(), Some("board cannot install apps"));
}
