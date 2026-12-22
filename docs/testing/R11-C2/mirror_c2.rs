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


 use std::os::windows::fs::OpenOptionsExt;
 let state=dir.join("config.state.json");
 let mirror=dir.join("config.state.bak.json");
 let hold=std::fs::OpenOptions::new().read(true).share_mode(1).open(&mirror).unwrap();
 cfg.lock.hotkey="Ctrl+Alt+Shift+J".into();
 let ack=a.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision:before.1});
 let saved=get(&mut a);
 drop(hold);
 std::fs::rename(&state,dir.join("saved")).unwrap();
 let recovered=get(&mut start());
 std::fs::rename(&mirror,dir.join("old")).unwrap();
 std::fs::write(&state,b"{bad").unwrap();
 let lost=get(&mut start());
 println!("applied={} ack={} restored={} both_invalid={} same={}",matches!(ack,ResponseKind::Applied),saved.1,recovered.1,lost.1,recovered==saved);
 assert!(saved==recovered);
}
