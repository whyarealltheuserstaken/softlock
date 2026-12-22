use softlock_core::{RequestKind,ResponseKind,Role,UserConfig};
use softlock_service::{Authority,ServicePlatform,OsLock};
#[test]
fn saved_settings_and_revision_survive_authority_recreation(){

 let dir=std::env::temp_dir().join(format!("slc2-{}",std::process::id()));
 std::fs::create_dir(&dir).unwrap();
 let mut accepted=0;
 for n in 0..12 {
 let mut children=vec![];
 for i in 0..2 {
 children.push(std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","writer"]).env("QA_DIR",&dir).env("QA_SLOT",format!("{n}-{i}")).spawn().unwrap());
 }
 for i in 0..2 {let st=std::time::Instant::now();while !dir.join(format!("{n}-{i}")).exists(){assert!(st.elapsed().as_secs()<10);std::thread::yield_now();}}
 std::fs::write(dir.join(format!("go{n}")),b"go").unwrap();
 let wins=children.iter_mut().filter_map(|c|c.wait().unwrap().code()).filter(|x|*x==42).count();
 if wins==2{accepted+=1;}
 }
 println!("double_accept={accepted}/12");
 assert_eq!(accepted,0);
}
#[test]
fn writer(){
 let Ok(d)=std::env::var("QA_DIR") else{return};
 let dir=std::path::PathBuf::from(d);
 let slot=std::env::var("QA_SLOT").unwrap();
 let (n,i)=slot.split_once('-').unwrap();
 let mut a=Authority::new(ServicePlatform::new(OsLock::Fails),true);
 a.set_config_dir(dir.clone());
 a.load_existing_config(&std::fs::read_to_string(dir.join("config.toml")).unwrap_or_default());
 let ResponseKind::Config{revision,..}=a.handle_public(Role::App,RequestKind::GetConfig) else {panic!()};
 let mut cfg=UserConfig::default();
 cfg.lock.hotkey=if i=="0"{"Ctrl+Alt+Shift+J"}else{"Ctrl+Alt+Shift+K"}.into();
 let go=dir.join(format!("go{n}"));
 std::fs::write(dir.join(&slot),b"ready").unwrap();
 let st=std::time::Instant::now();
 while !go.exists(){assert!(st.elapsed().as_secs()<12);std::thread::yield_now();}
 let r=a.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision:revision});
 std::process::exit(if matches!(r,ResponseKind::Applied){42}else{43});
}
