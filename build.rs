use std::{env,fs,path::PathBuf,process::Command};
fn main(){
    println!("cargo:rerun-if-changed=assets/Aero.ico");
    println!("cargo:rerun-if-changed=assets/Aero.rc");
    println!("cargo:rerun-if-env-changed=RC_EXE");
    if env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows"){return}
    let kits=PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default()).join("Windows Kits/10/bin");
    let rc=env::var_os("RC_EXE").map(PathBuf::from).or_else(||
        fs::read_dir(kits).ok()?.flatten().map(|d|d.path().join("x64/rc.exe")).filter(|f|f.is_file()).max()
    ).unwrap_or_else(||PathBuf::from("rc.exe"));
    let out=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("Aero.res");
    let result=Command::new(rc).args(["/nologo","/fo"]).arg(&out).arg("assets/Aero.rc").status().expect("Instala Windows SDK o configura RC_EXE");
    assert!(result.success(),"No se pudo compilar el icono de Aero");
    println!("cargo:rustc-link-arg={}",out.display());
}
