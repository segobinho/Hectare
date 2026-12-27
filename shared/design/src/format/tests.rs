use super::{Language, local, local_date};
use hectare_core::{Age, ByteSize, FileKind, Timestamp};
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
fn long_dates_have_the_month_name_and_the_hour() {
    let moments = |second| {
        let time = local(Timestamp::from_unix(second).unwrap(), &TimeZone::UTC).unwrap();
        [PT.moment(time), EN.moment(time)]
    };
    // 1º de dezembro de 2026, 18:04.
    let evening = moments(1_796_148_240);
    assert_eq!(evening, ["1 dez. 2026, 18:04", "Dec 1, 2026, 6:04 PM"]);
    let midnight = moments(1_796_083_200);
    assert_eq!(midnight, ["1 dez. 2026, 00:00", "Dec 1, 2026, 12:00 AM"]);
    let noon = moments(1_796_126_400);
    assert_eq!(noon[1], "Dec 1, 2026, 12:00 PM");
}

#[test]
fn differences_always_have_a_sign() {
    assert_eq!(PT.difference(3 << 29), "+1,5 GB");
    assert_eq!(EN.difference(-(3 << 29)), "\u{2212}1.5 GB");
    assert_eq!(PT.difference(0), "0 B");
    assert_eq!(PT.difference(i64::MIN), "\u{2212}8,0 EB");
}

#[test]
fn codes_return_to_the_same_language() {
    for language in Language::ALL {
        assert_eq!(Language::from_code(language.code()), Some(language));
    }
    assert_eq!(Language::from_code("xx"), None);
}

#[test]
fn kinds_ages_and_columns_follow_the_language() {
    let (portuguese, english) = (Language::Portuguese, Language::English);
    assert_eq!(portuguese.kind(FileKind::Archive), "Compactados");
    assert_eq!(english.kind(FileKind::Archive), "Archives");
    assert_eq!(portuguese.age(Age::Older), "Mais de 2 anos");
    assert_eq!(english.age(Age::Older), "Over 2 years");
    // Onde a vírgula separa os decimais, ela não pode separar as colunas.
    assert_eq!(portuguese.column_separator(), ';');
    assert_eq!(english.column_separator(), ',');
    for language in Language::ALL {
        let mut names: Vec<_> = FileKind::ALL.map(|kind| language.kind(kind)).into();
        names.extend(Age::ALL.map(|age| language.age(age)));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), FileKind::ALL.len() + Age::ALL.len());
    }
}
