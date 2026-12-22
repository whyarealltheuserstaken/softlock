from pathlib import Path
p=Path('crates/softlock-service/src/authority.rs')
s=p.read_text()
for token,label in [('atomic_write_file(&config_path, toml.as_bytes())?;','projection'),('// Update recoverable backup mirror atomically','primary'),('match prev_state_bytes {','rollback'),('let _ = atomic_write_file(&config_path, prev_toml.as_bytes());','undo')]:
 hook='if std::env::var("CUT").as_deref()==Ok("'+label+'"){std::process::exit(83);}'
 assert token in s,token
 s=s.replace(token,token+hook if label=='projection' else hook+'\n'+token)
p.write_text(s)
t=Path('crates/softlock-service/tests')
q=(t/'lossC1.rs').read_text()
(t/'crash_c3.rs').write_text(q[:q.index('#[test]')]+'''
#[test] fn crash(){
 let root=std::env::temp_dir().join(format!("closure-{}",std::process::id()));
 for cut in ["first","projection","primary","rollback","undo"]{
 let dir=root.join(cut);
 std::fs::create_dir_all(&dir).unwrap();
'''+q[q.index(' let path='):q.index(' let mut a=start')]+'''
 if cut!="first"{
 let mut a=start();let (_,base_revision)=get(&mut a);
 cfg.lock.hotkey="Ctrl+Alt+Shift+K".into();
 assert_eq!(a.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision}),ResponseKind::Applied);
 }
 let status=std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","worker"]).env("DIR_QA",&dir).env("CUT",if cut=="first"{"projection"}else{cut}).status().unwrap();
 assert_eq!(status.code(),Some(83));
 let mut a=start();let (doc,base_revision)=get(&mut a);
 let stale=a.handle_public(Role::App,RequestKind::PutConfig{toml:doc.clone(),base_revision});
 println!("cut={cut} revision={base_revision} pending_visible={} subsequent={stale:?}",doc.contains("Ctrl+Alt+Shift+J"));
 }}
#[test] fn worker(){
 let Ok(d)=std::env::var("DIR_QA")else{return};
 let dir=std::path::PathBuf::from(d);
 let mut a=Authority::new(ServicePlatform::new(OsLock::Fails),true);a.set_config_dir(dir.clone());
 a.load_existing_config(&std::fs::read_to_string(dir.join("config.toml")).unwrap());
 let ResponseKind::Config{revision,..}=a.handle_public(Role::App,RequestKind::GetConfig)else{panic!()};
 use std::os::windows::fs::OpenOptionsExt;
 let _held=if matches!(std::env::var("CUT").unwrap().as_str(),"rollback"|"undo"){Some(std::fs::OpenOptions::new().read(true).share_mode(1).open(dir.join("config.state.bak.json")).unwrap())}else{None};
 let mut cfg=UserConfig::default();cfg.lock.hotkey="Ctrl+Alt+Shift+J".into();
 a.handle_public(Role::App,RequestKind::PutConfig{toml:cfg.to_toml_document().unwrap(),base_revision:revision});
}
''')
