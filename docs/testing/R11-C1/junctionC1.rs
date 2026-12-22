use softlock_core::{RequestKind,ResponseKind,Role,UserConfig};
use softlock_service::{Authority,ServicePlatform,OsLock};
#[test]
fn junction_refused(){
 let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../qa-local/linked");
 assert!(dir.is_dir());
 let mut a=Authority::new(ServicePlatform::new(OsLock::Fails),true);
 a.set_config_dir(dir.clone());
 let ResponseKind::Config{revision,..}=a.handle_public(Role::App,RequestKind::GetConfig) else {panic!()};
 let mut cfg=UserConfig::default();
 cfg.lock.hotkey="Ctrl+Alt+Shift+K".into();
 assert!(matches!(a.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision:revision}),ResponseKind::Invalid{..}));
 assert!(!dir.join("config.state.json").exists() && !dir.join("config.toml").exists());
}
