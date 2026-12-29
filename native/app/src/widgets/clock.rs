/// Local time of a Unix time in milliseconds, as `21:40`.
pub fn time_of_day(milliseconds: i64) -> String {
    if milliseconds <= 0 {
        return "--:--".into();
    }
    let seconds = (milliseconds / 1000) as libc::time_t;
    local(seconds).map_or_else(
        || "--:--".into(),
        |time| format!("{:02}:{:02}", time.tm_hour, time.tm_min),
    )
}

/// The local hour of now, from 0 to 24 with its minutes.
pub fn hour() -> f32 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    local(now as libc::time_t).map_or(12., |time| time.tm_hour as f32 + time.tm_min as f32 / 60.)
}

fn local(seconds: libc::time_t) -> Option<libc::tm> {
    let mut time: libc::tm = unsafe { std::mem::zeroed() };
    (!unsafe { libc::localtime_r(&seconds, &mut time) }.is_null()).then_some(time)
}
