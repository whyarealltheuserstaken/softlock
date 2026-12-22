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

 use std::os::windows::fs::OpenOptionsExt;
 let hold=std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
 cfg.lock.hotkey="Ctrl+Alt+Shift+J".into();
 let response=a.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision:before.1});
 assert!(matches!(response,ResponseKind::Invalid{..}));
 assert!(get(&mut a)==before);
 drop(hold);
 drop(a);
 let state=dir.join("config.state.json");
 let data:serde_json::Value=serde_json::from_slice(&std::fs::read(&state).unwrap()).unwrap();
 let mut b=start();
 let after=get(&mut b);
 println!("ack={} state={} restart={} same_doc={}",before.1,data["revision"],after.1,after.0==before.0);
 let stale=b.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision});
 println!("stale_accepted={}",matches!(stale,ResponseKind::Applied));
 assert!(before==after);
}
