use astral_lua::api::Mode;
use astral_lua::handle::OwnedLua;
use astral_lua::host::calendar::{Zone, parse};
use astral_lua::host::test_globals;
use astral_lua::libraries;

const BERLIN: &str = "calendar.set_zone({ { 0, 60 }, { 1774746000000, 120 }, { 1792890000000, 60 }, { 1806195600000, 120 } })\n";

fn run(script: &str) -> String {
    let mut lua = OwnedLua::new();
    lua.open_libraries(&libraries::STANDARD);
    test_globals::install(&mut lua);
    let source = format!("{BERLIN}{script}");
    let succeeded = lua.load(source.as_bytes(), "=calendar", Mode::Text) && lua.pcall(0, 1);
    let message = lua.display(-1);
    assert!(succeeded, "{message}");

    message
}

#[test]
fn dates_are_read_the_way_discord_and_people_write_them() {
    let noon = Some(1_798_200_000_000);

    for text in [
        "2026-12-25T12:00:00.000000+00:00",
        "2026-12-25T12:00:00Z",
        "2026-12-25t13:00:00+01:00",
        "2026-12-25T06:30:00-0530",
        " 2026-12-25 12:00 UTC ",
        "2026-12-25 12:00",
    ] {
        assert_eq!(parse(text, &Zone::Utc), noon, "{text}");
    }

    assert_eq!(
        parse("2026-12-25T12:00:00.25", &Zone::Utc),
        noon.map(|noon| noon + 250)
    );
    assert_eq!(parse("1969-12-31T23:59:59.999Z", &Zone::Local), Some(-1));
    assert_eq!(parse("2024-2-9 7:05", &Zone::Utc), Some(1_707_462_300_000));

    for text in [
        "",
        "tomorrow",
        "2026-13-01",
        "2026-02-29",
        "2026-00-10",
        "2026-12-25T24:00:00Z",
        "2026-12-25T12:60:00Z",
        "2026-12-25 12",
        "2026-12-25T12:00:00.Z",
        "2026-12-25T12:00:00+1",
        "2026-12-25T12:00:00Z later",
        "2026-12-25x",
        "２０２６-12-25",
    ] {
        assert_eq!(parse(text, &Zone::Utc), None, "{text}");
    }
}

#[test]
fn a_time_without_a_zone_is_one_on_the_phones_clock() {
    assert_eq!(
        run("return calendar.parse('2026-12-25 18:00') - calendar.parse('2026-12-25T17:00:00Z')"),
        "0"
    );
    assert_eq!(
        run("return calendar.parse('2026-07-01') - calendar.parse('2026-06-30T22:00:00Z')"),
        "0"
    );
    assert_eq!(
        run("return calendar.parse('2026-10-25 02:30') - calendar.parse('2026-10-25T00:30:00Z')"),
        "0"
    );
    assert_eq!(
        run("return calendar.parse('2026-03-29 02:30') - calendar.parse('2026-03-29T01:30:00Z')"),
        "0"
    );
}

#[test]
fn parts_and_moments_turn_into_each_other() {
    assert_eq!(
        run("local at = calendar.parts(1798135200250)
            return table.concat({ at.year, at.month, at.day, at.hour, at.minute, at.second, at.millisecond, at.weekday, at.day_of_year, at.offset_minutes }, ' ')"),
        "2026 12 24 19 0 0 250 4 358 60"
    );
    assert_eq!(
        run(
            "for moment = -60000000000000, 100000000000000, 777777777777 do
                local parts = calendar.parts(moment, { utc = true })
                assert(calendar.from_parts(parts, { utc = true }) == moment)
            end
            return calendar.from_parts({ year = 2026, month = 2, day = 30 })"
        ),
        "nil"
    );
    assert!(
        run("return select(2, pcall(calendar.from_parts, { month = 2 }))")
            .contains("'year' is missing")
    );
    assert!(
        run("return select(2, pcall(calendar.from_parts, { year = 2026, day = 'x' }))")
            .contains("'day' is not a whole number")
    );
}

#[test]
fn days_and_months_keep_the_time_of_day() {
    let shown = |script: &str| {
        run(&format!(
            "local parse, add = calendar.parse, calendar.add
            local at = calendar.parts({script})
            return string.format('%d-%02d-%02d %02d:%02d', at.year, at.month, at.day, at.hour, at.minute)"
        ))
    };

    assert_eq!(
        shown("add(parse('2026-10-24 18:00'), { days = 1 })"),
        "2026-10-25 18:00"
    );
    assert_eq!(
        shown("add(parse('2026-10-24 18:00'), { hours = 24 })"),
        "2026-10-25 17:00"
    );
    assert_eq!(
        shown("add(parse('2027-01-31 09:00'), { months = 1 })"),
        "2027-02-28 09:00"
    );
    assert_eq!(
        shown("add(parse('2028-02-29'), { years = -1, days = 1, minutes = 5 })"),
        "2027-03-01 00:05"
    );
    assert_eq!(
        shown("add(parse('2026-01-15'), { months = -13, weeks = 1 })"),
        "2024-12-22 00:00"
    );
    assert_eq!(run("return calendar.add(0, { years = 9000 })"), "nil");
}

#[test]
fn a_day_starts_at_midnight_on_the_phone() {
    let start = |unit: &str| {
        run(&format!(
            "local at = calendar.parts(calendar.start_of('{unit}', calendar.parse('2026-10-25 18:42:10')))
            return string.format('%d-%02d-%02d %02d:%02d', at.year, at.month, at.day, at.hour, at.minute)"
        ))
    };

    assert_eq!(start("minute"), "2026-10-25 18:42");
    assert_eq!(start("hour"), "2026-10-25 18:00");
    assert_eq!(start("day"), "2026-10-25 00:00");
    assert_eq!(start("week"), "2026-10-19 00:00");
    assert_eq!(start("month"), "2026-10-01 00:00");
    assert_eq!(start("year"), "2026-01-01 00:00");
    assert!(run("return select(2, pcall(calendar.start_of, 'decade'))").contains("'decade'"));
    assert_eq!(
        run(
            "return calendar.days_between(calendar.parse('2026-10-24 23:59'), calendar.parse('2026-10-25 00:01'))"
        ),
        "1"
    );
    assert_eq!(
        run(
            "return calendar.days_between(calendar.parse('2026-10-26'), calendar.parse('2026-10-25'))"
        ),
        "-1"
    );
}

#[test]
fn a_clock_in_a_named_place_follows_its_own_summer_time() {
    let shown = |zone: &str, moment: &str| {
        run(&format!(
            "local moment = calendar.parse('{moment}')
            local at = calendar.parts(moment, {{ zone = '{zone}' }})
            local zone = calendar.zone('{zone}', moment)
            assert(at.offset_minutes == zone.offset_minutes)
            return string.format('%d-%02d-%02d %02d:%02d %s %s %s', at.year, at.month, at.day, at.hour, at.minute, zone.abbreviation, tostring(zone.dst), zone.name)"
        ))
    };

    assert_eq!(
        shown("Europe/London", "2026-01-15T12:00:00Z"),
        "2026-01-15 12:00 GMT false Europe/London"
    );
    assert_eq!(
        shown("europe/london", "2026-07-15T12:00:00Z"),
        "2026-07-15 13:00 BST true Europe/London"
    );
    assert_eq!(
        shown("Australia/Darwin", "2026-12-31T20:00:00Z"),
        "2027-01-01 05:30 ACST false Australia/Darwin"
    );
    assert_eq!(
        shown("America/New_York", "2045-07-01T12:00:00Z"),
        "2045-07-01 08:00 EDT true America/New_York"
    );
    assert_eq!(
        run("local zone = { zone = 'America/New_York' }
            return calendar.from_parts(calendar.parts(1798135200250, zone), zone)"),
        "1798135200250"
    );
}

#[test]
fn a_time_zone_the_phone_does_not_know_is_reported() {
    for name in ["Europe/Atlantis", "", "../etc/passwd", "/etc/passwd"] {
        assert_eq!(
            run(&format!("return calendar.zone('{name}')")),
            "nil",
            "{name}"
        );
    }

    assert!(
        run("return select(2, pcall(calendar.parts, 0, { zone = 'Europe/Atlantis' }))")
            .contains("no time zone 'Europe/Atlantis'")
    );
}

#[test]
fn the_known_time_zones_are_places_in_order() {
    assert_eq!(
        run("local names, known = calendar.zones(), {}
            for position, name in names do
                known[name] = true
                assert(position == 1 or names[position - 1] < name, name)
                assert(calendar.zone(name), name)
            end
            return table.concat({ tostring(#names > 300), tostring(known['Asia/Tokyo']), tostring(known.UTC), tostring(known.EST5EDT) }, ' ')"),
        "true true true nil"
    );
}
