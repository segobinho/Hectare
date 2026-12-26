use super::{Language, local_date};
use hectare_core::{ByteSize, Timestamp};
use jiff::tz::{TimeZone, offset};

const PT: Language = Language::Portuguese;
const EN: Language = Language::English;

#[test]
fn separates_thousands() {
    for (value, pt, en) in [
        (0, "0", "0"),
        (999, "999", "999"),
        (1_000, "1.000", "1,000"),
        (2_071_000, "2.071.000", "2,071,000"),
    ] {
        assert_eq!((PT.count(value), EN.count(value)), (pt.into(), en.into()));
    }
    assert_eq!(PT.count(u64::MAX), "18.446.744.073.709.551.615");
}

#[test]
fn sizes_use_the_decimal_mark_of_the_language() {
    let size = ByteSize::new(3 << 29);
    assert_eq!(PT.size(size), "1,5 GB");
    assert_eq!(EN.size(size), "1.5 GB");
    assert_eq!(PT.size(ByteSize::new(12)), "12 B");
}

#[test]
fn percent_rounds_to_the_nearest_tenth() {
    let percent = |part, total| PT.percent(ByteSize::new(part), ByteSize::new(total));
    assert_eq!(percent(1, 3), "33,3");
    assert_eq!(percent(2, 3), "66,7");
    assert_eq!(percent(5, 5), "100,0");
    assert_eq!(percent(0, 0), "0,0");
    assert_eq!(percent(u64::MAX, u64::MAX), "100,0");
}

#[test]
fn dates_follow_the_time_zone_and_the_language() {
    // 1º de janeiro de 2026, 01:00 em Londres.
    let time = Timestamp::from_unix(1_767_229_200).unwrap();
    let zone = TimeZone::fixed(offset(-3));
    let date = local_date(time, &zone).unwrap();
    assert_eq!(PT.day(date), "31/12/2025");
    assert_eq!(EN.day(date), "12/31/2025");
}

#[test]
fn codes_return_to_the_same_language() {
    for language in Language::ALL {
        assert_eq!(Language::from_code(language.code()), Some(language));
    }
    assert_eq!(Language::from_code("xx"), None);
}
