//! the directory that git puts into what it has to write to answer
use kfk_store::Store;
use std::fs;

/// `<data home>/land.<pid>`, for as long as this is held. One that a kfk left there that was stopped in the middle is
/// removed with it.
pub struct Aside(pub String);

impl Aside {
    pub fn new(s: &Store) -> std::io::Result<Aside> {
        for e in fs::read_dir(&s.kh)?.flatten() {
            let left = e.file_name().to_string_lossy().strip_prefix("land.").and_then(|pid| pid.parse().ok());
            if left.is_some_and(|pid: i64| !kfk_util::alive(pid)) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
        let at = format!("{}/land.{}", s.kh, std::process::id());
        fs::create_dir_all(&at)?;
        Ok(Aside(at))
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
