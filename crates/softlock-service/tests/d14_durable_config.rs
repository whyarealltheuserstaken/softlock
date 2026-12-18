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
