//! A date typed as only its day and month, `0101`, takes its year from the
//! profile's accounting period: it is the one date inside the period with that
//! day and month. When there is no such date, or there are two (a period longer
//! than a year), nothing is guessed and the field asks for the full date.

use jiff::civil::Date;

/// Shown when no date inside the accounting period has the typed day and month.
pub const NOT_IN_PERIOD_HINT: &str =
    "This day and month is not in the accounting period. Type the full date.";
/// Shown when the accounting period holds the typed day and month twice.
pub const TWICE_IN_PERIOD_HINT: &str =
    "This day and month is in the accounting period twice. Type the full date.";

/// Whether `raw` is a day and month alone: exactly four ASCII digits.
pub fn is_short_date(raw: &str) -> bool {
    raw.len() == 4 && raw.bytes().all(|byte| byte.is_ascii_digit())
}

/// The order of the four digits, following the configured date order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortDateOrder {
    /// `DDMM`, for day-month-year.
    DayMonth,
    /// `MMDD`, for year-month-day.
    MonthDay,
}

/// The profile's accounting period, first and last day included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountingYear {
    start: Date,
    end: Date,
}

impl AccountingYear {
    /// `None` when the period ends before it starts.
    pub fn new(start: Date, end: Date) -> Option<Self> {
        (start <= end).then_some(Self { start, end })
    }

    /// The first day of the period.
    pub fn start(&self) -> Date {
        self.start
    }

    /// The last day of the period.
    pub fn end(&self) -> Date {
        self.end
    }

    /// Whether `date` is inside the period, first and last day included. A date
    /// outside it is still valid, but a form asks before it saves one.
    pub fn contains(&self, date: Date) -> bool {
        (self.start..=self.end).contains(&date)
    }

    /// The date inside the period for `raw` when it is exactly four digits,
    /// `None` for any other value. The error is the hint to show.
    pub fn complete(&self, raw: &str, order: ShortDateOrder) -> Option<Result<Date, &'static str>> {
        if !is_short_date(raw) {
            return None;
        }
        let (first, second) = (raw[..2].parse::<i8>().ok()?, raw[2..].parse::<i8>().ok()?);
        let (day, month) = match order {
            ShortDateOrder::DayMonth => (first, second),
            ShortDateOrder::MonthDay => (second, first),
        };
        let mut dates = (self.start.year()..=self.end.year())
            .filter_map(|year| Date::new(year, month, day).ok())
            .filter(|date| self.contains(*date));
        Some(match (dates.next(), dates.next()) {
            (Some(date), None) => Ok(date),
            (None, _) => Err(NOT_IN_PERIOD_HINT),
            (Some(_), Some(_)) => Err(TWICE_IN_PERIOD_HINT),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn year(start: &str, end: &str) -> AccountingYear {
        AccountingYear::new(start.parse().unwrap(), end.parse().unwrap()).unwrap()
    }

    fn date(value: &str) -> Date {
        value.parse().unwrap()
    }

    #[test]
    fn a_calendar_year_gives_its_own_year() {
        let calendar = year("2026-01-01", "2026-12-31");
        assert_eq!(calendar.complete("0101", ShortDateOrder::DayMonth), Some(Ok(date("2026-01-01"))));
        assert_eq!(calendar.complete("3112", ShortDateOrder::DayMonth), Some(Ok(date("2026-12-31"))));
        assert_eq!(calendar.complete("1231", ShortDateOrder::MonthDay), Some(Ok(date("2026-12-31"))));
    }

    #[test]
    fn a_business_year_takes_the_year_from_the_month() {
        let business = year("2025-07-01", "2026-06-30");
        assert_eq!(business.complete("0108", ShortDateOrder::DayMonth), Some(Ok(date("2025-08-01"))));
        assert_eq!(business.complete("0101", ShortDateOrder::DayMonth), Some(Ok(date("2026-01-01"))));
    }

    #[test]
    fn a_day_and_month_outside_the_period_or_in_no_year_is_not_guessed() {
        let partial = year("2026-03-01", "2026-12-31");
        assert_eq!(partial.complete("0101", ShortDateOrder::DayMonth), Some(Err(NOT_IN_PERIOD_HINT)));
        let calendar = year("2026-01-01", "2026-12-31");
        for raw in ["2902", "3213", "0000", "3104"] {
            assert_eq!(calendar.complete(raw, ShortDateOrder::DayMonth), Some(Err(NOT_IN_PERIOD_HINT)), "{raw}");
        }
        assert_eq!(year("2028-01-01", "2028-12-31").complete("2902", ShortDateOrder::DayMonth), Some(Ok(date("2028-02-29"))));
    }

    #[test]
    fn a_period_longer_than_a_year_does_not_guess_a_day_it_holds_twice() {
        let long = year("2025-04-01", "2026-12-31");
        assert_eq!(long.complete("0105", ShortDateOrder::DayMonth), Some(Err(TWICE_IN_PERIOD_HINT)));
        assert_eq!(long.complete("0102", ShortDateOrder::DayMonth), Some(Ok(date("2026-02-01"))));
    }

    #[test]
    fn anything_but_four_digits_is_left_alone() {
        let calendar = year("2026-01-01", "2026-12-31");
        for raw in ["", "010", "01012", "01012026", "01-1", "dnes", "０１０１"] {
            assert_eq!(calendar.complete(raw, ShortDateOrder::DayMonth), None, "{raw}");
        }
    }

    #[test]
    fn a_date_is_in_the_period_from_its_first_to_its_last_day() {
        let business = year("2025-07-01", "2026-06-30");
        assert!(business.contains(date("2025-07-01")));
        assert!(business.contains(date("2026-01-15")));
        assert!(business.contains(date("2026-06-30")));
        assert!(!business.contains(date("2025-06-30")));
        assert!(!business.contains(date("2026-07-01")));
        assert!(!business.contains(date("2012-01-01")));
    }

    #[test]
    fn a_period_ending_before_it_starts_is_rejected() {
        assert_eq!(AccountingYear::new(date("2026-02-01"), date("2026-01-31")), None);
    }
}
