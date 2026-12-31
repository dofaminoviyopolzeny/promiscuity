// Значок и манифест те же, что у лаунчера.
use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rustc-check-cfg=cfg(port)"); println!("cargo:rerun-if-changed=data/panel.rc"); println!("cargo:rerun-if-changed=build.rs"); let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("panel.res");
    let root = PathBuf::from("C:/Program Files (x86)/Windows Kits/10/bin"); let mut v: Vec<_> = fs::read_dir(&root).expect("нужен Windows SDK").flatten().map(|e| e.path().join("x64/rc.exe")).filter(|p| p.exists()).collect(); v.sort();
    let r = Command::new(v.pop().expect("нет rc.exe в Windows SDK")).args(["/nologo", "/fo"]).arg(&out).arg("panel.rc").current_dir("data").output().unwrap(); assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout)); println!("cargo:rustc-link-arg-bins={}", out.display()); println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}
