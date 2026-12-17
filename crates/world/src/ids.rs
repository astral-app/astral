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

pub fn moment(stamp: &str) -> i64 {
    let part = |from: usize, to: usize| {
        stamp
            .get(from..to)
            .and_then(|digits| digits.parse::<i64>().ok())
            .unwrap_or_default()
    };
    let (month, day) = (part(5, 7), part(8, 10));
    let year = part(0, 4) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;

    days * DAY_MS
        + part(11, 13) * 3_600_000
        + part(14, 16) * 60_000
        + part(17, 19) * 1000
        + part(20, 23)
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
