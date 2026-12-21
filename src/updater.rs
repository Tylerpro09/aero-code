const CHANNELS:[&str;4]=["stable","beta","dev","canary"];
fn installed_build()->(&'static str,String){
    let v=env!("CARGO_PKG_VERSION");
    match option_env!("AERO_DEV_REV") {
        Some(rev) if rev.len()>=7 && rev.bytes().all(|b|b.is_ascii_hexdigit()) => ("dev",format!("{v}+dev.{rev}")),
        _=>("stable",v.to_string()),
    }
}
fn update_dir()->Option<PathBuf>{
 Some(std::env::current_exe().ok()?.parent()?.join("AeroUpdate/channels"))
}
fn update_json(file:&str)->serde_json::Value {
 update_dir().and_then(|p|fs::read(p.join(file)).ok())
 .and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_else(||serde_json::json!({}))
}
fn update_status()->serde_json::Value {
 let mut state=update_json("state.json");
 let (channel,version)=installed_build();
 state["installed"]=serde_json::json!(channel);
 state["version"]=serde_json::json!(version);
 serde_json::json!({"state":state,"prefs":update_json("prefs.json")})
}
fn run_update(mode:&str,channel:&str,digest:&str)->bool {
 if std::env::args().any(|s| matches!(s.as_str(),"--private"|"--test"|"--aero-health")){return false}
 let Some(cache)=update_dir() else{return false};
 let Some(root)=cache.parent().and_then(|p|p.parent()) else{return false};
 if fs::create_dir_all(&cache).is_err(){return false}
 if mode=="cancel"{return fs::write(cache.join("cancel"),[]).is_ok()}
 let data=include_bytes!("../dist/AeroUpdater.exe");
 let tool=cache.join("channel-helper.exe");
 if fs::read(&tool).ok().as_deref()!=Some(data.as_slice()) && fs::write(&tool,data).is_err(){return false}
 std::process::Command::new(tool).arg(mode).arg(root).arg(std::process::id().to_string())
 .arg(channel).arg(digest).arg(installed_build().0).arg(installed_build().1).current_dir(&cache).spawn().is_ok()
}
fn updater(mode:&str){
 if mode=="apply" && update_json("state.json")["pending"].as_str().unwrap_or("").is_empty(){return}
 run_update(mode,"","");
}
