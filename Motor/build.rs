fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    println!("cargo:rerun-if-changed=../assets/Aero.ico");
    println!("cargo:rerun-if-env-changed=RC_EXE");
    let kits = std::path::PathBuf::from(std::env::var_os("ProgramFiles(x86)").unwrap_or_default()).join("Windows Kits/10/bin");
    let rc = std::env::var_os("RC_EXE").map(std::path::PathBuf::from).or_else(||
        std::fs::read_dir(kits).ok()?.flatten().map(|d| d.path().join("x64/rc.exe")).filter(|f| f.is_file()).max()
    ).unwrap_or_else(|| "rc.exe".into());
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let script = out.join("Dev.rc");
    std::fs::write(&script, "101 ICON \"../assets/Aero.ico\"\n").unwrap();
    let res = out.join("Dev.res");
    assert!(std::process::Command::new(rc).args(["/nologo", "/fo"]).arg(&res).arg(script).status().unwrap().success());
    println!("cargo:rustc-link-arg={}",res.display());
}
