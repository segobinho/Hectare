use super::Age;
use crate::Timestamp;

const DAY: i64 = 86_400;

#[test]
fn age_uses_the_given_date() {
    let now = Timestamp::from_unix(2_000 * DAY).unwrap();
    let ages = [
        (-5, Age::Month),
        (30, Age::Month),
        (31, Age::HalfYear),
        (182, Age::HalfYear),
        (183, Age::Year),
        (365, Age::Year),
        (366, Age::TwoYears),
        (730, Age::TwoYears),
        (731, Age::Older),
    ];
    for (days, expected) in ages {
        let modified = Timestamp::from_unix((2_000 - days) * DAY).unwrap();
        assert_eq!(Age::at(now, modified), expected, "{days} dias");
    }
}
