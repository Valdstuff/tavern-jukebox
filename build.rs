use std::process::Command;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let rc = format!("{}/icon.rc", out);
    let ico = format!("{}/TavernJukebox.ico", std::env::var("CARGO_MANIFEST_DIR").unwrap()).replace('\\', "/");
    let v = std::env::var("CARGO_PKG_VERSION").unwrap();
    let nums: Vec<&str> = v.split('.').collect();
    let ver = format!("VALUE \"FileDescription\", \"Tavern Jukebox\"\nVALUE \"ProductName\", \"Tavern Jukebox\"\nVALUE \"InternalName\", \"TavernJukebox\"\nVALUE \"OriginalFilename\", \"TavernJukebox.exe\"\nVALUE \"FileVersion\", \"{v}\"\nVALUE \"ProductVersion\", \"{v}\"");
    std::fs::write(&rc, format!("1 ICON \"{}\"\n1 VERSIONINFO\nFILEVERSION {n0},{n1},{n2},0\nPRODUCTVERSION {n0},{n1},{n2},0\nBEGIN\nBLOCK \"StringFileInfo\"\nBEGIN\nBLOCK \"040904B0\"\nBEGIN\n{}\nEND\nEND\nBLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x409, 1200\nEND\nEND\n", ico, ver, n0 = nums[0], n1 = nums[1], n2 = nums[2])).unwrap();
    let obj = format!("{}/icon.o", out);
    let ok = Command::new("x86_64-w64-mingw32-windres").args([&rc, "-O", "coff", "-o", &obj]).status().unwrap().success();
    assert!(ok);
    println!("cargo:rustc-link-arg={}", obj);
    println!("cargo:rerun-if-changed=TavernJukebox.ico");
}
