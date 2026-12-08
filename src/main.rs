#![forbid(unsafe_code)]
use landlock_lsm::*;

fn main() {
    let kver = std::process::Command::new("uname")
        .arg("-r")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let lsm_text = std::fs::read_to_string("/sys/kernel/security/lsm")
        .or_else(|_| std::fs::read_to_string(format!("/boot/config-{kver}")))
        .unwrap_or_default();
    let cfg = std::fs::read_to_string(format!("/boot/config-{kver}")).unwrap_or_default();
    let a = assess(&lsm_text, &cfg, &kver);
    println!("kernel: {kver}");
    println!("LSM order: {}", a.lsms.join(" → "));
    println!("config: enabled={} builtin={}", a.cfg_on, a.builtin);
    println!("active={} abi={:?}", a.active, a.abi);
    for w in &a.warnings {
        println!("warning: {w}");
    }
}
