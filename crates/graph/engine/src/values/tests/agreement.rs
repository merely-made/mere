//! Queries read numbers and times with `oxsdatatypes`. Both readers know the same texts and tell the same values apart,
//! but `oxsdatatypes` also reads `inf` and `nan`, and a duration with nothing behind its `T`.

use std::str::FromStr;

use oxsdatatypes as xsd;
use proptest::prelude::*;

use super::super::{Datatype, Reading};
use super::read;

fn agree<T: FromStr + Copy>(
    datatype: Datatype,
    texts: &[String; 2],
    same: impl Fn(T, T) -> bool,
) -> Result<(), TestCaseError> {
    let values = texts.each_ref().map(|text| match read(datatype, text) {
        Reading::Value(value) => Some(value),
        _ => None,
    });
    let parsed = texts.each_ref().map(|text| text.parse::<T>().ok());
    for at in [0, 1] {
        let (read, parsed) = (values[at].is_some(), parsed[at].is_some());
        prop_assert_eq!(read, parsed, "{:?} {:?}", datatype, &texts[at]);
    }
    if let ([Some(one), Some(other)], [Some(first), Some(second)]) = (values, parsed) {
        prop_assert_eq!(one == other, same(first, second), "{:?} {:?}", datatype, texts);
    }
    Ok(())
}

fn two(pattern: &str) -> impl Strategy<Value = [String; 2]> + use<> {
    let text = || proptest::string::string_regex(pattern).expect("a pattern");
    [text(), text()]
}

fn floats() -> impl Strategy<Value = [String; 2]> {
    two("[+-]?([019]{0,2}([.][01]{0,2})?([eE][+-]?[0-9]{0,3})?|INF)|NaN")
}

const DAY: &str = "-?[0-2][09]0[0-9]-(0[0-9]|1[0-3])-([0-2][0-9]|3[0-2])";
const TIME: &str = "(([0-2][0-9]:(00|59|60)|24:00):(00|59|60)([.][01]{0,2})?)";
const ZONE: &str = "(Z|[+-](00:00|0[0-9]:[0-6]0|1[0-5]:[03]0))?";

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4_000))]

    #[test]
    fn numbers(
        integers in two("[+-]?[01]{0,3}"),
        decimals in two("[+-]?[01]{0,2}([.][01]{0,2})?"),
        floats in floats(),
        truths in two("true|false|[01]{0,2}"),
    ) {
        agree(Datatype::Integer, &integers, xsd::Integer::is_identical_with)?;
        agree(Datatype::Decimal, &decimals, xsd::Decimal::is_identical_with)?;
        agree(Datatype::Float, &floats, xsd::Float::is_identical_with)?;
        agree(Datatype::Double, &floats, xsd::Double::is_identical_with)?;
        agree(Datatype::Boolean, &truths, xsd::Boolean::is_identical_with)?;
    }

    #[test]
    fn times(
        both in two(&format!("{DAY}T{TIME}{ZONE}")),
        dates in two(&format!("{DAY}{ZONE}")),
        times in two(&format!("{TIME}{ZONE}")),
        midnights in two("(1999-12-31T24|2000-01-01T00|2000-02-(28|29)T24|2000-03-01T00):00:00"),
    ) {
        agree(Datatype::DateTime, &both, xsd::DateTime::is_identical_with)?;
        agree(Datatype::DateTime, &midnights, xsd::DateTime::is_identical_with)?;
        agree(Datatype::Date, &dates, xsd::Date::is_identical_with)?;
        agree(Datatype::Time, &times, xsd::Time::is_identical_with)?;
    }

    #[test]
    fn parts_of_dates(
        months in two(&format!("-?[0-2][09]0[0-9]-(0[0-9]|1[0-3]){ZONE}")),
        years in two(&format!("-?[0-2][09]?0[0-9]{ZONE}")),
        month_days in two(&format!("--(0[0-9]|1[0-3])-([0-2][0-9]|3[0-2]){ZONE}")),
        days in two(&format!("---([0-2][0-9]|3[0-2]){ZONE}")),
        lone_months in two(&format!("--(0[0-9]|1[0-3]){ZONE}")),
    ) {
        agree(Datatype::YearMonth, &months, xsd::GYearMonth::is_identical_with)?;
        agree(Datatype::Year, &years, xsd::GYear::is_identical_with)?;
        agree(Datatype::MonthDay, &month_days, xsd::GMonthDay::is_identical_with)?;
        agree(Datatype::Day, &days, xsd::GDay::is_identical_with)?;
        agree(Datatype::Month, &lone_months, xsd::GMonth::is_identical_with)?;
    }

    #[test]
    fn durations(
        months in two("-?P([01]Y)?([01]2?M)?"),
        days in two("-?P([01]D)?(T(2?4?H)?([06]0?M)?([06]?0?([.]0?5?)?S)?)?"),
        all in two("-?P([01]Y)?([01]2?M)?([01]D)?(T(24H)?([06]0?M)?([01]([.][05]{0,2})?S)?)?"),
    ) {
        let [days, all] = [days, all].map(|two| two.map(|text| text.trim_end_matches('T').to_owned()));
        agree(Datatype::YearMonthDuration, &months, xsd::YearMonthDuration::is_identical_with)?;
        agree(Datatype::DayTimeDuration, &days, xsd::DayTimeDuration::is_identical_with)?;
        agree(Datatype::Duration, &months, xsd::Duration::is_identical_with)?;
        agree(Datatype::Duration, &days, xsd::Duration::is_identical_with)?;
        agree(Datatype::Duration, &all, xsd::Duration::is_identical_with)?;
    }
}
