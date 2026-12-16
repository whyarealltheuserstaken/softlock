use softlock_core::{RequestKind,ResponseKind,Role,UserConfig};
use softlock_service::{Authority,ServicePlatform,OsLock};
#[test]
fn saved_settings_and_revision_survive_authority_recreation(){
 let dir=std::env::temp_dir().join(format!("sl11-restart-{}",std::process::id()));
 std::fs::create_dir(&dir).unwrap();
 let path=dir.join("config.toml");
 let mut cfg=UserConfig::default();
 std::fs::write(&path,cfg.to_toml_document().unwrap()).unwrap();
 let start=||{let mut a=Authority::new(ServicePlatform::new(OsLock::Fails),true);a.set_config_dir(dir.clone());a.load_existing_config(&std::fs::read_to_string(&path).unwrap());a};
 let get=|a:&mut Authority| {let ResponseKind::Config{toml,revision}=a.handle_public(Role::App,RequestKind::GetConfig) else {panic!()};(toml,revision)};
 let mut a=start();
 let (_,base_revision)=get(&mut a);
 cfg.lock.hotkey="Ctrl+Alt+Shift+K".into();
 assert_eq!(a.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision}),ResponseKind::Applied);
 let before=get(&mut a);
 assert!(before.0.contains("Ctrl+Alt+Shift+K"));
 drop(a);
 let after=get(&mut start());
 println!("before={} after={} equal_document={}",before.1,after.1,before.0==after.0);
 assert!(before==after);
}
