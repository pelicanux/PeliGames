/// Local time of a Unix time in milliseconds, as `21:40`.
pub fn time_of_day(milliseconds: i64) -> String {
    if milliseconds <= 0 {
        return "--:--".into();
    }
    let seconds = (milliseconds / 1000) as libc::time_t;
    let mut time: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&seconds, &mut time) }.is_null() {
        return "--:--".into();
    }
    format!("{:02}:{:02}", time.tm_hour, time.tm_min)
}
