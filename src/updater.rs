fn updater(mode:&str){
    let Ok(exe)=std::env::current_exe() else{return};
    let Some(root)=exe.parent() else{return};
    let cache=root.join("AeroUpdate");
    if mode=="apply" && !cache.join("pending/ready").is_file(){return}
    if mode=="auto" && cache.join("last").metadata().and_then(|m|m.modified()).ok().and_then(|d|d.elapsed().ok()).is_some_and(|a|a.as_secs()<21600){return}
    if fs::create_dir_all(&cache).is_err(){return}
    let data=include_bytes!("../dist/AeroUpdater.exe");
    let tool=cache.join(format!("helper-{}.exe",env!("CARGO_PKG_VERSION")));
    if fs::read(&tool).ok().as_deref()!=Some(data.as_slice()) && fs::write(&tool,data).is_err(){return}
    if let Ok(list)=fs::read_dir(&cache){for entry in list.flatten(){let name=entry.file_name();let n=name.to_string_lossy();if n.starts_with("helper-")&&n.ends_with(".exe")&&entry.path()!=tool {let _=fs::remove_file(entry.path());}}}
    let _=std::process::Command::new(tool).arg(mode).arg(root).arg(std::process::id().to_string()).current_dir(&cache).spawn();
}
