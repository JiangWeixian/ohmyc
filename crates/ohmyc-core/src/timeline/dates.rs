use crate::error::ApiError;

pub(super) const MS_PER_DAY: i64 = 86_400_000;
pub(super) fn parse_ymd(date: &str) -> Result<chrono::NaiveDate, ApiError> {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|e| ApiError::InvalidInput(format!("date '{date}' is not YYYY-MM-DD: {e}")))
}

pub(super) fn date_to_utc_ms(date: chrono::NaiveDate) -> i64 {
    use chrono::{NaiveDateTime, NaiveTime, TimeZone, Utc};
    let ndt = NaiveDateTime::new(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap());
    Utc.from_utc_datetime(&ndt).timestamp_millis()
}

pub(super) fn ms_to_date_string(ms: i64) -> String {
    use chrono::{TimeZone, Utc};
    let dt = Utc.timestamp_millis_opt(ms).single().expect("valid ms");
    dt.format("%Y-%m-%d").to_string()
}

pub(super) fn generate_date_range(from: &str, to: &str) -> Result<Vec<String>, ApiError> {
    let start = parse_ymd(from)?;
    let end = parse_ymd(to)?;
    if start > end {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut cur = start;
    while cur <= end {
        out.push(cur.format("%Y-%m-%d").to_string());
        cur = cur.succ_opt().expect("date increment");
    }
    Ok(out)
}
