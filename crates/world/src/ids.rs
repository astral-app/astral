const DISCORD_EPOCH_MS: i64 = 1_420_070_400_000;
const TIMESTAMP_SHIFT: u32 = 22;
const DAY_MS: i64 = 86_400_000;

pub fn snowflake(at_ms: i64, sequence: u64) -> String {
    let since = u64::try_from(at_ms - DISCORD_EPOCH_MS).unwrap_or_default();

    ((since << TIMESTAMP_SHIFT) + sequence).to_string()
}

pub fn created_at(id: &str) -> i64 {
    let number: u64 = id.parse().unwrap_or_default();

    i64::try_from(number >> TIMESTAMP_SHIFT).unwrap_or_default() + DISCORD_EPOCH_MS
}

pub fn number(id: &str) -> u64 {
    id.parse().unwrap_or_default()
}

pub fn timestamp(at_ms: i64) -> String {
    let days = at_ms.div_euclid(DAY_MS);
    let within = at_ms.rem_euclid(DAY_MS);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}000+00:00",
        within / 3_600_000,
        within / 60_000 % 60,
        within / 1000 % 60,
        within % 1000
    )
}
