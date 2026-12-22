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
 let mut a=start();let mut other=start();
 let (_,base_revision)=get(&mut a);
 cfg.lock.hotkey="Ctrl+Alt+Shift+K".into();
 assert_eq!(a.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision}),ResponseKind::Applied);
 let before=get(&mut a);
 assert!(before.0.contains("Ctrl+Alt+Shift+K"));

 let state=dir.join("config.state.json");
 let bak=dir.join("intact.bak");
 std::fs::rename(&state,&bak).unwrap();
 let missing=get(&mut start());
 std::fs::write(&state,b"{truncated").unwrap();
 let corrupt=get(&mut start());
 std::fs::rename(&bak,&state).unwrap();
 cfg.lock.hotkey="Ctrl+Alt+Shift+J".into();
 let stale=other.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision});
 println!("ack={} missing={} corrupt={} second_authority_applied={}",before.1,missing.1,corrupt.1,matches!(stale,ResponseKind::Applied));
 assert!(missing==before && corrupt==before && !matches!(stale,ResponseKind::Applied));
}
