from pathlib import Path
base=Path('crates/softlock-app/src-tauri/src')
def extract(file,signature):
 s=(base/file).read_text(encoding='utf8')
 s=s[s.index(signature):]
 return s[:s.index('\n}')+2]
out="""use softlock_core::{Config,RequestKind,ResponseKind,Role,UpdateChannel};
use softlock_service::{Authority,OsLock,ServicePlatform};
use std::sync::Mutex;
static CONFIG_WRITE_LOCK: Mutex<()> = Mutex::new(());
static CONFIG_ERRORS: Mutex<String> = Mutex::new(String::new());
mod actions {
pub type Hotkey=();
pub fn hotkey_from_document(_: &str)->Option<Hotkey>{None}
pub fn default_hotkey(){}
}
mod updater {
use softlock_core::UpdateChannel;
"""+extract('../../../softlock-core/src/updater.rs','fn channel_name(')+'\n'+extract('updater.rs','pub fn rewrite_updates_toml(')+'\n}\n'+extract('owner.rs','fn save_settings_with<')+'\n'+'#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n'+extract('owner.rs','enum HotkeyRegistrationOutcome')+'\n'+extract('owner.rs','fn save_settings_and_register_with<')+'\n'+extract('owner.rs','fn apply_document_and_register_with<')+'\n'+extract('owner.rs','fn set_update_settings_with<')+"""
#[test]
fn real_orders(){
 for first in [false,true] {
 let mut a=Authority::new(ServicePlatform::new(OsLock::Fails),true);
 let mut tx=|req| Ok(a.handle_public(Role::App,req));
 let mut draft=Config::initial().parsed().clone();
 draft.lock.show_clock=false;
 for pref in [first,!first] {
 if pref {set_update_settings_with(Some(UpdateChannel::Dev),Some(false),&mut tx).unwrap();}
 else {save_settings_with(draft.clone(),&mut tx,||false).unwrap();}
 }
 let ResponseKind::Config{toml,..}=tx(RequestKind::GetConfig).unwrap() else {panic!()};
 let c=Config::parse(&toml).unwrap();
 assert!(!c.update_auto_check());assert_eq!(c.update_channel(),UpdateChannel::Dev);assert!(!c.parsed().lock.show_clock);
 }
}
#[test]
fn competing_write(){
 let mut a=Authority::new(ServicePlatform::new(OsLock::Fails),true);
 let mut draft=Config::initial().parsed().clone();
 draft.lock.show_clock=false;
 let mut calls=0;
 let result=save_settings_with(draft,|req|{
 calls+=1;
 if calls==3 {
 let ResponseKind::Config{revision,..}=a.handle_public(Role::App,RequestKind::GetConfig) else {panic!()};
 let toml=Config::initial().document().to_owned();
 assert_eq!(a.handle_public(Role::App,RequestKind::PutConfig{toml,base_revision:revision}),ResponseKind::Applied);
 }
 Ok(a.handle_public(Role::App,req))
 },||false);
 assert!(!result.is_ok_and(|v|v.0.lock.show_clock),"returned success with requested clock edit undone");
}
"""
Path('crates/softlock-service/tests/r7_writer.rs').write_text(out,encoding='utf8')

with Path('crates/softlock-service/tests/r7_writer.rs').open('a',encoding='utf8') as f:
 f.write("""
#[test]
fn confirmation_pair(){
 for approved in [false,true] {
 let mut writes=vec![];
 let r=save_settings_with(Config::initial().parsed().clone(),|req|match req {
 RequestKind::GetConfig=>Ok(ResponseKind::Config{toml:Config::initial().document().to_owned(),revision:17}),
 RequestKind::PutConfig{toml,base_revision}=>{
 writes.push((toml,base_revision));
 if writes.len()==1 {Ok(ResponseKind::NeedsConfirmation{fields:vec![]})}
 else {Ok(ResponseKind::Conflict)}
 },
 _=>panic!()
 },||approved);
 assert!(r.is_err());
 assert_eq!(writes.len(),if approved{2}else{1});
 assert_eq!(writes[0].1,17);
 if approved {assert_eq!(writes[0],writes[1]);}
 }
}
""")

with Path('crates/softlock-service/tests/r7_writer.rs').open('a',encoding='utf8') as f:
 f.write("""
#[test]
fn rollback_orders(){
 for case in ["conflict","unreachable","lost_registration"] {
 let mut a=Authority::new(ServicePlatform::new(OsLock::Fails),true);
 let mut next=Config::initial().parsed().clone();
 next.lock.hotkey="Ctrl+Alt+Shift+K".to_owned();
 let mut puts=0;
 let mut registered=false;
 let err=save_settings_and_register_with(next,|req|{
 if let RequestKind::PutConfig{base_revision,..}=&req{
 puts+=1;
 if puts==2 {
 if case=="unreachable"{return Err("offline".into())}
 if case=="conflict"{
 let mut newer=Config::initial().parsed().clone();
 newer.updates.auto_check=false;
 assert_eq!(a.handle_public(Role::App,RequestKind::PutConfig{toml:newer.to_toml_document().unwrap(),base_revision:*base_revision}),ResponseKind::Applied);
 }
 }
 }
 Ok(a.handle_public(Role::App,req))
 },||false,|_,_|{registered=false;HotkeyRegistrationOutcome::NeitherRegistered}).unwrap_err();
 let ResponseKind::Config{toml,..}=a.handle_public(Role::App,RequestKind::GetConfig) else{panic!()};
 eprintln!("{case} {err:?}");
 assert_eq!(puts,2);
 if case=="conflict"{assert!(!Config::parse(&toml).unwrap().update_auto_check());assert!(err[0].contains("concurrently"))}
 if case=="unreachable"{assert!(err[0].contains("could not restore"))}
 assert!(registered || !err[0].contains("kept the previous hotkey"),"unverified registration reported as kept");
 }
}
""")
