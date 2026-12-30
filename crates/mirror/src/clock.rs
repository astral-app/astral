use astral_base::local_clock::LocalZone;

const DISCORD_EPOCH_MS: i64 = 1_420_070_400_000;
const DAY_MS: i64 = 86_400_000;
const MINUTE_MS: i64 = 60_000;

const AGES: [(i64, &str, &str); 5] = [
    (525_600, "y", "year"),
    (43_200, "mo", "month"),
    (1440, "d", "day"),
    (60, "h", "hour"),
    (1, "m", "minute"),
];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[derive(Clone, Copy, Debug)]
pub struct Clock<'a> {
    pub now_ms: i64,
    pub zone: &'a LocalZone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Date {
    year: i64,
    month: usize,
    day: i64,
}

pub fn sent_at(id: &str) -> i64 {
    id.parse::<u64>()
        .map_or(0, |id| (id >> 22).cast_signed() + DISCORD_EPOCH_MS)
}

fn date_of(day: i64) -> Date {
    let shifted = day + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let from_march = (5 * of_year + 2) / 153;

    let month = if from_march < 10 {
        from_march + 3
    } else {
        from_march - 9
    };

    Date {
        year: year_of_era + era * 400 + i64::from(month <= 2),
        month: usize::try_from(month).unwrap_or(1),
        day: of_year - (153 * from_march + 2) / 5 + 1,
    }
}

impl Clock<'_> {
    fn local(self, at: i64) -> i64 {
        at + self.zone.offset_ms(at)
    }

    pub fn day(self, at: i64) -> i64 {
        self.local(at).div_euclid(DAY_MS)
    }

    pub fn time(self, at: i64) -> String {
        let minutes = self.local(at).rem_euclid(DAY_MS) / MINUTE_MS;

        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    }

    pub fn date(self, at: i64) -> String {
        let date = date_of(self.day(at));

        format!("{} {}, {}", MONTHS[date.month - 1], date.day, date.year)
    }

    pub fn brief(self, at: i64) -> String {
        let date = date_of(self.day(at));
        let month = &MONTHS[date.month - 1][..3];

        format!("{month} {}, {}", date.day, date.year)
    }

    pub fn short(self, at: i64) -> String {
        let time = self.time(at);

        match self.day(self.now_ms) - self.day(at) {
            0 => time,
            1 => format!("Yesterday at {time}"),
            _ => {
                let date = date_of(self.day(at));
                let year = date.year.rem_euclid(100);

                format!("{}/{}/{year:02}, {time}", date.month, date.day)
            }
        }
    }

    pub fn ago(self, at: i64) -> (String, String) {
        let minutes = ((self.now_ms - at) / MINUTE_MS).max(0);
        let (count, short, long) = AGES
            .iter()
            .find(|(length, ..)| minutes >= *length)
            .map_or((0, "m", "minute"), |(length, short, long)| {
                (minutes / length, *short, *long)
            });
        let plural = if count == 1 { "" } else { "s" };

        (
            format!("{count}{short}"),
            format!("{count} {long}{plural} ago"),
        )
    }

    pub fn spoken(self, at: i64) -> String {
        let time = self.time(at);

        match self.day(self.now_ms) - self.day(at) {
            0 => format!("Today at {time}"),
            1 => format!("Yesterday at {time}"),
            _ => format!("{} at {time}", self.date(at)),
        }
    }
}
