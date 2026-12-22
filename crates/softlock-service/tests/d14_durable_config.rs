use softlock_core::{RequestKind, ResponseKind, Role, UserConfig};
use softlock_service::{Authority, OsLock, ServicePlatform};

fn unique_temp_dir(tag: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("sl11-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn saved_settings_and_revision_survive_authority_recreation() {
    let dir = unique_temp_dir("restart");
    let path = dir.join("config.toml");
    let mut cfg = UserConfig::default();
    std::fs::write(&path, cfg.to_toml_document().unwrap()).unwrap();
    let start = || {
        let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        a.set_config_dir(dir.clone());
        a.load_existing_config(&std::fs::read_to_string(&path).unwrap());
        a
    };
    let get = |a: &mut Authority| {
        let ResponseKind::Config { toml, revision } =
            a.handle_public(Role::App, RequestKind::GetConfig)
        else {
            panic!()
        };
        (toml, revision)
    };
    let mut a = start();
    let (_, base_revision) = get(&mut a);
    cfg.lock.hotkey = "Ctrl+Alt+Shift+K".into();
    assert_eq!(
        a.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: cfg.to_toml_document().unwrap(),
                base_revision
            }
        ),
        ResponseKind::Applied
    );
    let before = get(&mut a);
    assert!(before.0.contains("Ctrl+Alt+Shift+K"));
    drop(a);
    let after = get(&mut start());
    assert_eq!(before, after);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn d14_conflict_and_stale_writer_preserve_persisted_config_and_revision() {
    let dir = unique_temp_dir("conflict");
    let path = dir.join("config.toml");
    let initial = UserConfig::default();
    std::fs::write(&path, initial.to_toml_document().unwrap()).unwrap();

    let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
    a.set_config_dir(dir.clone());
    a.load_existing_config(&std::fs::read_to_string(&path).unwrap());
    let ResponseKind::Config { revision: rev0, .. } =
        a.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!()
    };

    let mut first = initial.clone();
    first.lock.show_clock = false;
    assert_eq!(
        a.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: first.to_toml_document().unwrap(),
                base_revision: rev0,
            }
        ),
        ResponseKind::Applied
    );

    // Stale writer using rev0 MUST receive Conflict and MUST NOT overwrite disk or revision.
    let mut stale = initial.clone();
    stale.lock.hotkey = "Ctrl+Alt+Shift+Z".into();
    assert_eq!(
        a.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: stale.to_toml_document().unwrap(),
                base_revision: rev0,
            }
        ),
        ResponseKind::Conflict
    );

    drop(a);
    let mut restarted = Authority::new(ServicePlatform::new(OsLock::Fails), true);
    restarted.set_config_dir(dir.clone());
    restarted.load_existing_config(&std::fs::read_to_string(&path).unwrap());
    let ResponseKind::Config { toml, revision } =
        restarted.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!()
    };
    assert_eq!(revision, rev0 + 1);
    assert!(toml.contains("show_clock = false"));
    assert!(!toml.contains("Ctrl+Alt+Shift+Z"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn d14_failed_commit_rolls_back_in_memory_and_never_reports_applied() {
    // Point config_dir at a non-existent path so persistence fails cleanly.
    let missing_dir = std::env::temp_dir().join(format!(
        "sl11-missing-dir-{}-never-created",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&missing_dir);

    let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
    a.set_config_dir(missing_dir);
    let ResponseKind::Config {
        toml: before_toml,
        revision: before_rev,
    } = a.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!()
    };

    let mut next = UserConfig::default();
    next.lock.hotkey = "Ctrl+Alt+Shift+M".into();
    let res = a.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: next.to_toml_document().unwrap(),
            base_revision: before_rev,
        },
    );
    assert!(
        matches!(res, ResponseKind::Invalid { .. }),
        "failed persistence must never report Applied: {res:?}"
    );

    // In-memory config and revision must be rolled back to pre-write values.
    let ResponseKind::Config {
        toml: after_toml,
        revision: after_rev,
    } = a.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!()
    };
    assert_eq!(after_rev, before_rev);
    assert_eq!(after_toml, before_toml);
}

#[test]
fn d14_corrupt_state_record_falls_back_cleanly_to_original_config_file() {
    let dir = unique_temp_dir("corrupt");
    let path = dir.join("config.toml");
    let mut cfg = UserConfig::default();
    cfg.lock.hotkey = "Ctrl+Alt+Shift+J".into();
    std::fs::write(&path, cfg.to_toml_document().unwrap()).unwrap();
    // Simulate a truncated/corrupted state record from an interrupted write.
    std::fs::write(dir.join("config.state.json"), b"{truncated").unwrap();

    let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
    a.set_config_dir(dir.clone());
    a.load_existing_config(&std::fs::read_to_string(&path).unwrap());
    let ResponseKind::Config { toml, revision } =
        a.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!()
    };
    assert_eq!(revision, 1);
    assert!(toml.contains("Ctrl+Alt+Shift+J"));
    // Because state authority was damaged/lost (corrupt primary without valid mirror),
    // writes MUST be refused instead of silently resetting durable revision ownership.
    cfg.lock.hotkey = "Ctrl+Alt+Shift+Q".into();
    let refused = a.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: cfg.to_toml_document().unwrap(),
            base_revision: revision,
        },
    );
    assert!(
        matches!(refused, ResponseKind::Invalid { .. }),
        "authority-lost store must refuse writes: {refused:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn d14_boundary_locked_toml_leaves_committed_state_and_revision_intact() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = unique_temp_dir("boundary");
    let path = dir.join("config.toml");
    let mut cfg = UserConfig::default();
    std::fs::write(&path, cfg.to_toml_document().unwrap()).unwrap();
    let start = || {
        let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        a.set_config_dir(dir.clone());
        a.load_existing_config(&std::fs::read_to_string(&path).unwrap());
        a
    };
    let get = |a: &mut Authority| {
        let ResponseKind::Config { toml, revision } =
            a.handle_public(Role::App, RequestKind::GetConfig)
        else {
            panic!()
        };
        (toml, revision)
    };

    let mut a = start();
    let (_, base_revision) = get(&mut a);
    cfg.lock.hotkey = "Ctrl+Alt+Shift+K".into();
    assert_eq!(
        a.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: cfg.to_toml_document().unwrap(),
                base_revision,
            }
        ),
        ResponseKind::Applied
    );
    let before = get(&mut a);

    // Hold config.toml without delete sharing -> second write MUST fail and leave state at before.1.
    let hold = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .unwrap();
    cfg.lock.hotkey = "Ctrl+Alt+Shift+J".into();
    let res = a.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: cfg.to_toml_document().unwrap(),
            base_revision: before.1,
        },
    );
    assert!(matches!(res, ResponseKind::Invalid { .. }));
    assert_eq!(get(&mut a), before);
    drop(hold);
    drop(a);

    let mut b = start();
    let after = get(&mut b);
    assert_eq!(before, after);
    // Stale base_revision MUST still return Conflict after restart.
    let stale = b.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: cfg.to_toml_document().unwrap(),
            base_revision,
        },
    );
    assert_eq!(stale, ResponseKind::Conflict);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn d14_missing_or_corrupt_primary_recovers_from_mirror_and_rejects_second_authority_stale_write() {
    let dir = unique_temp_dir("loss");
    let path = dir.join("config.toml");
    let mut cfg = UserConfig::default();
    std::fs::write(&path, cfg.to_toml_document().unwrap()).unwrap();
    let start = || {
        let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        a.set_config_dir(dir.clone());
        a.load_existing_config(&std::fs::read_to_string(&path).unwrap());
        a
    };
    let get = |a: &mut Authority| {
        let ResponseKind::Config { toml, revision } =
            a.handle_public(Role::App, RequestKind::GetConfig)
        else {
            panic!()
        };
        (toml, revision)
    };

    let mut a = start();
    let mut other = start();
    let (_, base_revision) = get(&mut a);
    cfg.lock.hotkey = "Ctrl+Alt+Shift+K".into();
    assert_eq!(
        a.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: cfg.to_toml_document().unwrap(),
                base_revision,
            }
        ),
        ResponseKind::Applied
    );
    let before = get(&mut a);

    // Missing primary state record -> recovers exact (toml, revision) from backup mirror.
    let state = dir.join("config.state.json");
    let bak = dir.join("intact.bak");
    std::fs::rename(&state, &bak).unwrap();
    let missing = get(&mut start());
    assert_eq!(missing, before);

    // Corrupt primary state record -> recovers exact (toml, revision) from backup mirror.
    std::fs::write(&state, b"{truncated").unwrap();
    let corrupt = get(&mut start());
    assert_eq!(corrupt, before);
    std::fs::rename(&bak, &state).unwrap();

    // Independent authority initialized at base_revision MUST receive Conflict.
    cfg.lock.hotkey = "Ctrl+Alt+Shift+J".into();
    let stale = other.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: cfg.to_toml_document().unwrap(),
            base_revision,
        },
    );
    assert_eq!(stale, ResponseKind::Conflict);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn d14_concurrent_process_writers_accept_at_most_one() {
    let dir = unique_temp_dir("proc-c2");
    let mut double_accepts = 0;
    for n in 0..12 {
        let mut children = Vec::new();
        for i in 0..2 {
            children.push(
                std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "d14_process_writer_helper"])
                    .env("D14_PROC_DIR", &dir)
                    .env("D14_PROC_SLOT", format!("{n}-{i}"))
                    .spawn()
                    .unwrap(),
            );
        }
        for i in 0..2 {
            let st = std::time::Instant::now();
            while !dir.join(format!("{n}-{i}")).exists() {
                assert!(st.elapsed().as_secs() < 10);
                std::thread::yield_now();
            }
        }
        std::fs::write(dir.join(format!("go{n}")), b"go").unwrap();
        let wins = children
            .iter_mut()
            .filter_map(|c| c.wait().unwrap().code())
            .filter(|code| *code == 42)
            .count();
        if wins == 2 {
            double_accepts += 1;
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(double_accepts, 0);
}

#[test]
fn d14_process_writer_helper() {
    let Ok(d) = std::env::var("D14_PROC_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(d);
    let slot = std::env::var("D14_PROC_SLOT").unwrap();
    let (n, i) = slot.split_once('-').unwrap();
    let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
    a.set_config_dir(dir.clone());
    a.load_existing_config(&std::fs::read_to_string(dir.join("config.toml")).unwrap_or_default());
    let ResponseKind::Config { revision, .. } = a.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!()
    };
    let mut cfg = UserConfig::default();
    cfg.lock.hotkey = if i == "0" {
        "Ctrl+Alt+Shift+J"
    } else {
        "Ctrl+Alt+Shift+K"
    }
    .into();
    let go = dir.join(format!("go{n}"));
    std::fs::write(dir.join(&slot), b"ready").unwrap();
    let st = std::time::Instant::now();
    while !go.exists() {
        assert!(st.elapsed().as_secs() < 12);
        std::thread::yield_now();
    }
    let r = a.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: cfg.to_toml_document().unwrap(),
            base_revision: revision,
        },
    );
    std::process::exit(if matches!(r, ResponseKind::Applied) {
        42
    } else {
        43
    });
}

#[cfg(windows)]
#[test]
fn d14_locked_mirror_aborts_commit_and_authority_loss_refuses_writes() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = unique_temp_dir("mirror-c2");
    let path = dir.join("config.toml");
    let mut cfg = UserConfig::default();
    std::fs::write(&path, cfg.to_toml_document().unwrap()).unwrap();
    let start = || {
        let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        a.set_config_dir(dir.clone());
        a.load_existing_config(&std::fs::read_to_string(&path).unwrap());
        a
    };
    let get = |a: &mut Authority| {
        let ResponseKind::Config { toml, revision } =
            a.handle_public(Role::App, RequestKind::GetConfig)
        else {
            panic!()
        };
        (toml, revision)
    };

    let mut a = start();
    let (_, base_revision) = get(&mut a);
    cfg.lock.hotkey = "Ctrl+Alt+Shift+K".into();
    assert_eq!(
        a.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: cfg.to_toml_document().unwrap(),
                base_revision,
            }
        ),
        ResponseKind::Applied
    );
    let before = get(&mut a);

    let state = dir.join("config.state.json");
    let mirror = dir.join("config.state.bak.json");
    let hold = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&mirror)
        .unwrap();
    cfg.lock.hotkey = "Ctrl+Alt+Shift+J".into();
    let ack = a.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: cfg.to_toml_document().unwrap(),
            base_revision: before.1,
        },
    );
    assert!(
        matches!(ack, ResponseKind::Invalid { .. }),
        "denied mirror update must abort commit: {ack:?}"
    );
    let saved = get(&mut a);
    assert_eq!(saved, before);
    drop(hold);

    // Removing primary recovers exact saved record from mirror.
    std::fs::rename(&state, dir.join("saved")).unwrap();
    let recovered = get(&mut start());
    assert_eq!(recovered, saved);

    // Removing mirror and corrupting primary triggers AuthorityLost -> refuses writes.
    std::fs::rename(&mirror, dir.join("old")).unwrap();
    std::fs::write(&state, b"{bad").unwrap();
    let mut lost_auth = start();
    let (_, lost_rev) = get(&mut lost_auth);
    let refused = lost_auth.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: cfg.to_toml_document().unwrap(),
            base_revision: lost_rev,
        },
    );
    assert!(matches!(refused, ResponseKind::Invalid { .. }));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn d14_startup_reconciles_stale_compatibility_toml_from_authoritative_state() {
    let dir = unique_temp_dir("reconcile-toml");
    let path = dir.join("config.toml");
    let mut cfg = UserConfig::default();
    let initial_toml = cfg.to_toml_document().unwrap();
    std::fs::write(&path, &initial_toml).unwrap();

    let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
    a.set_config_dir(dir.clone());
    a.load_existing_config(&initial_toml);
    let ResponseKind::Config { revision: rev0, .. } =
        a.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!()
    };

    cfg.lock.hotkey = "Ctrl+Alt+Shift+P".into();
    assert_eq!(
        a.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: cfg.to_toml_document().unwrap(),
                base_revision: rev0,
            }
        ),
        ResponseKind::Applied
    );
    drop(a);

    // Simulate a stale compatibility config.toml left on disk after commit.
    std::fs::write(&path, &initial_toml).unwrap();
    let mut b = Authority::new(ServicePlatform::new(OsLock::Fails), true);
    b.set_config_dir(dir.clone());
    b.load_existing_config(&std::fs::read_to_string(&path).unwrap());
    let ResponseKind::Config { toml, revision } =
        b.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!()
    };
    assert_eq!(revision, rev0 + 1);
    assert!(toml.contains("Ctrl+Alt+Shift+P"));
    let disk_toml = std::fs::read_to_string(&path).unwrap();
    assert!(
        disk_toml.contains("Ctrl+Alt+Shift+P"),
        "startup must reconcile stale compatibility config.toml from authoritative state"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
