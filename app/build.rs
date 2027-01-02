// Шейдеры собираются здесь, в готовой программе компилятора нет.
use std::{env, fs, path::PathBuf, process::Command, thread};
fn fxc() -> PathBuf {
    let root = PathBuf::from("C:/Program Files (x86)/Windows Kits/10/bin");
    let mut v: Vec<_> = fs::read_dir(&root).expect("нужен Windows SDK").flatten().map(|e| e.path().join("x64/fxc.exe")).filter(|p| p.exists()).collect();
    v.sort(); v.pop().expect("нет fxc.exe в Windows SDK")
}
fn main() {
    println!("cargo:rerun-if-changed=src/shaders.hlsl"); println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/shaders.glsl"); println!("cargo:rustc-check-cfg=cfg(port)"); let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let win = env::var("CARGO_CFG_WINDOWS").is_ok(); if !win && env::var("CARGO_FEATURE_PORTABLE").is_err() { panic!("для Mac собирай с --features portable"); }
    // в готовую программу шейдеры OpenGL уходят текстом, комментарии там ни к чему
    if env::var("CARGO_FEATURE_PORTABLE").is_ok() { println!("cargo:rustc-cfg=port"); let s = fs::read_to_string("src/shaders.glsl").unwrap(); let s: Vec<_> = s.lines().map(|l| l.split("//").next().unwrap().trim_end()).filter(|l| !l.is_empty()).collect(); fs::write(out.join("shaders.glsl"), s.join("\n") + "\n").unwrap(); }
    if !win { return; } let fxc = fxc();
    let list = [("vs_geo", "vs"), ("vs_list", "vs"), ("vs_far", "vs"), ("vs_water", "vs"), ("vs_sea", "vs"), ("vs_full", "vs"), ("vs_sky", "vs"), ("vs_cube", "vs"), ("vs_doll", "vs"),
        ("ps_geo", "ps"), ("ps_cut", "ps"), ("ps_far", "ps"), ("ps_shade", "ps"), ("ps_water", "ps"), ("ps_sky", "ps"), ("ps_cube", "ps"), ("ps_doll", "ps"), ("ps_bright", "ps"), ("ps_blur", "ps"), ("ps_rays", "ps"), ("ps_post", "ps"), ("ps_out", "ps"), ("cs_mark", "cs"), ("cs_pack", "cs")];
    let t: Vec<_> = list.iter().map(|&(e, k)| { let (o, f) = (out.join(format!("{e}.cso")), fxc.clone()); thread::spawn(move || {
        let r = Command::new(f).args(["/nologo", "/O3", "/Qstrip_debug", "/Qstrip_reflect", "/T", &format!("{k}_5_0"), "/E", e, "/Fo"]).arg(&o).arg("src/shaders.hlsl").output().unwrap();
        assert!(r.status.success(), "{e}: {}", String::from_utf8_lossy(&r.stderr)); }) }).collect();
    for h in t { h.join().unwrap(); }
    println!("cargo:rerun-if-changed=data/app.rc"); println!("cargo:rerun-if-changed=data/app.manifest"); println!("cargo:rerun-if-changed=data/app.ico"); let res = out.join("app.res"); let r = Command::new(fxc.with_file_name("rc.exe")).args(["/nologo", "/fo"]).arg(&res).arg("app.rc").current_dir("data").output().unwrap(); assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout)); println!("cargo:rustc-link-arg-bins={}", res.display()); println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}
