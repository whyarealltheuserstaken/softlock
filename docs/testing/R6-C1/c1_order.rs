use softlock_core::{Config, RequestKind, ResponseKind, Role};
use softlock_service::{Authority, OsLock, ServicePlatform};

#[test]
fn independent_orders() {
    for pref_first in [false, true] {
        let mut a = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        let get = |a: &mut Authority| {
            let ResponseKind::Config { toml, revision } = a.handle_public(Role::App, RequestKind::GetConfig) else {panic!("read")};
            (Config::parse(&toml).unwrap(), revision)
        };
        let mut draft = get(&mut a).0.parsed().clone();
        assert!(draft.updates.auto_check);
        draft.lock.show_clock = !draft.lock.show_clock;
        for pref in [pref_first, !pref_first] {
            let (cfg, base_revision) = get(&mut a);
            let mut value = draft.clone();
            if pref {
                value = cfg.parsed().clone();
                value.updates.auto_check = false;
            }
            let toml = value.to_toml_document().unwrap();
            assert_eq!(a.handle_public(Role::App, RequestKind::PutConfig { toml, base_revision }), ResponseKind::Applied);
            eprintln!("pref_first={pref_first} preference_write={pref} readback={}",get(&mut a).0.update_auto_check());
        }
        assert!(!get(&mut a).0.update_auto_check(), "preference lost");
    }
}
