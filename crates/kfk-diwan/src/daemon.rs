//! diwan as a background process
use crate::prelude::*;

/// v0.0.1 called this layer mizan; a daemon it started is still found, so an upgrade stops it instead of doubling it
const PID_FILES: [&str; 2] = ["diwan.pid", "mizan.pid"];

pub fn diwan_pid(kh: &str) -> Option<i64> {
    PID_FILES.iter().find_map(|f| std::fs::read_to_string(format!("{kh}/{f}")).ok().and_then(|x| x.trim().parse::<i64>().ok()).filter(|p| alive(*p)))
}

pub fn diwan_start(kh: &str) -> Result<String> {
    if let Some(p) = diwan_pid(kh) {
        return Ok(format!("diwan already running (pid {p})"));
    }
    let c = spawn_detached(kh, &["_diwan".into()], "diwan")?;
    std::fs::write(format!("{kh}/diwan.pid"), c.id().to_string())?;
    let _ = std::fs::remove_file(format!("{kh}/mizan.pid"));
    Ok(format!("diwan started (pid {}; log {kh}/log/diwan.log)", c.id()))
}

pub fn diwan_stop(kh: &str) -> String {
    match diwan_pid(kh) {
        Some(p) => {
            unsafe { libc::kill(p as i32, libc::SIGTERM) };
            "diwan stopped".into()
        }
        None => "diwan is not running".into(),
    }
}

pub fn diwan_loop(kh: &str, vault: &dyn Vault) -> ! {
    println!("{} diwan start pid {}", stamp(now(), "%F %T"), std::process::id());
    loop {
        let every = match Store::open(kh).and_then(|s| {
            for a in round(&s, vault)? {
                println!("{} {a}", stamp(now(), "%F %T"));
            }
            if let Err(e) = kfk_logs::sync_quiet(&s) {
                println!("{} log archive: {e}", stamp(now(), "%F %T"));
            }
            // (no less than a second between two rounds: `Store::goes_by`)
            Ok(s.goes_by("diwan_every"))
        }) {
            Ok(n) => n as u64,
            Err(e) => {
                println!("{} round failed: {e}", stamp(now(), "%F %T"));
                60
            }
        };
        std::thread::sleep(std::time::Duration::from_secs(every));
    }
}
