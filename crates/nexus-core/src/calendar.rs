//! The names the clock and the forecast write for days, months and the
//! half of the day, marked for translation. jiff's `strftime` writes them
//! in English only, so the strip asks here instead. A date is one whole
//! pattern ("{month} {day}") so a translation can put the day first.

use jiff::Zoned;
use jiff::civil::Weekday;

/// "Monday".
pub fn weekday(w: Weekday) -> &'static str {
    match w {
        Weekday::Monday => trc!("weekday", "Monday"),
        Weekday::Tuesday => trc!("weekday", "Tuesday"),
        Weekday::Wednesday => trc!("weekday", "Wednesday"),
        Weekday::Thursday => trc!("weekday", "Thursday"),
        Weekday::Friday => trc!("weekday", "Friday"),
        Weekday::Saturday => trc!("weekday", "Saturday"),
        Weekday::Sunday => trc!("weekday", "Sunday"),
    }
}

/// "Mon": the clock's narrow day, and the forecast's day columns.
pub fn weekday_short(w: Weekday) -> &'static str {
    match w {
        Weekday::Monday => trc!("weekday, short", "Mon"),
        Weekday::Tuesday => trc!("weekday, short", "Tue"),
        Weekday::Wednesday => trc!("weekday, short", "Wed"),
        Weekday::Thursday => trc!("weekday, short", "Thu"),
        Weekday::Friday => trc!("weekday, short", "Fri"),
        Weekday::Saturday => trc!("weekday, short", "Sat"),
        Weekday::Sunday => trc!("weekday, short", "Sun"),
    }
}

/// "November", for months 1–12.
pub fn month(m: i8) -> &'static str {
    match m {
        1 => trc!("month", "January"),
        2 => trc!("month", "February"),
        3 => trc!("month", "March"),
        4 => trc!("month", "April"),
        5 => trc!("month", "May"),
        6 => trc!("month", "June"),
        7 => trc!("month", "July"),
        8 => trc!("month", "August"),
        9 => trc!("month", "September"),
        10 => trc!("month", "October"),
        11 => trc!("month", "November"),
        _ => trc!("month", "December"),
    }
}

/// "Nov", for months 1–12.
pub fn month_short(m: i8) -> &'static str {
    match m {
        1 => trc!("month, short", "Jan"),
        2 => trc!("month, short", "Feb"),
        3 => trc!("month, short", "Mar"),
        4 => trc!("month, short", "Apr"),
        5 => trc!("month, short", "May"),
        6 => trc!("month, short", "Jun"),
        7 => trc!("month, short", "Jul"),
        8 => trc!("month, short", "Aug"),
        9 => trc!("month, short", "Sep"),
        10 => trc!("month, short", "Oct"),
        11 => trc!("month, short", "Nov"),
        _ => trc!("month, short", "Dec"),
    }
}

/// "AM" or "PM" on a 12-hour clock.
pub fn meridiem(hour: i8) -> &'static str {
    if hour < 12 {
        trc!("clock", "AM")
    } else {
        trc!("clock", "PM")
    }
}

/// "November 22".
pub fn date(now: &Zoned) -> String {
    let (month, day) = (month(now.month()), now.day());
    // Translators: the clock's date; put {day} first if your language does.
    trc!("date", "{month} {day}", month = month, day = day)
}

/// "Nov 22".
pub fn date_short(now: &Zoned) -> String {
    let (month, day) = (month_short(now.month()), now.day());
    // Translators: the clock's date where the card is narrow.
    trc!("date, short", "{month} {day}", month = month, day = day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In English the names are exactly what `strftime` writes, for every
    /// day of a year and both halves of the day.
    #[test]
    fn english_matches_strftime() {
        let mut t: Zoned = "2026-01-01T00:00:00[UTC]".parse().unwrap();
        for _ in 0..366 {
            assert_eq!(weekday(t.weekday()), t.strftime("%A").to_string());
            assert_eq!(weekday_short(t.weekday()), t.strftime("%a").to_string());
            assert_eq!(date(&t), t.strftime("%B %-d").to_string());
            assert_eq!(date_short(&t), t.strftime("%b %-d").to_string());
            t = t.tomorrow().unwrap();
        }
        for h in 0..24 {
            let at = t.with().hour(h).build().unwrap();
            assert_eq!(meridiem(at.hour()), at.strftime("%p").to_string());
        }
    }
}
