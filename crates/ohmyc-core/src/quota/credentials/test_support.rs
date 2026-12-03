use chrono::Utc;
use std::io::Write;

pub(super) fn write_file(dir: &std::path::Path, rel: &str, contents: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = std::fs::File::create(path).unwrap();
    file.write_all(contents.as_bytes()).unwrap();
}

pub(super) fn future_epoch_ms() -> i64 {
    Utc::now().timestamp_millis() + 3_600_000
}

pub(super) fn past_epoch_ms() -> i64 {
    Utc::now().timestamp_millis() - 3_600_000
}
