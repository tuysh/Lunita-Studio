//! Dates belong to the reader's local calendar. Persist absolute instants only.
use jiff::{Timestamp, Zoned};

pub(crate) fn snapshot(seconds: i64, now: &Zoned) -> String {
    let Ok(instant) = Timestamp::from_second(seconds) else {
        return "Fecha desconocida".into();
    };
    let local = instant.to_zoned(now.time_zone().clone());
    let format = if local.date() == now.date() {
        "Hoy, %H:%M"
    } else if now.date().yesterday().ok() == Some(local.date()) {
        "Ayer, %H:%M"
    } else {
        "%d/%m/%Y · %H:%M"
    };
    local.strftime(format).to_string()
}

pub(crate) fn recent(instant: Timestamp, now: &Zoned) -> String {
    let age = now.timestamp().as_second() - instant.as_second();
    let local = instant.to_zoned(now.time_zone().clone());
    if local.date() == now.date() && age >= -60 {
        match age {
            ..=59 => "Ahora".to_owned(),
            60..=3599 => format!("Hace {} min", age / 60),
            _ => format!("Hace {} h", age / 3600),
        }
    } else if now.date().yesterday().ok() == Some(local.date()) {
        "Ayer".to_owned()
    } else {
        local.strftime("%d/%m/%Y").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::tz::{TimeZone, offset};

    fn instant(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn snapshots_and_modifications_cross_midnight_in_the_readers_zone() {
        let now = instant("2026-12-15T19:21:00Z").to_zoned(TimeZone::fixed(offset(-6)));
        let examples = [
            ("2026-12-15T19:20:50Z", "Ahora", "Hoy, 13:20"),
            ("2026-12-15T19:13:00Z", "Hace 8 min", "Hoy, 13:13"),
            ("2026-12-15T17:21:00Z", "Hace 2 h", "Hoy, 11:21"),
            ("2026-12-15T05:55:00Z", "Ayer", "Ayer, 23:55"),
            ("2026-12-10T01:03:00Z", "09/12/2026", "09/12/2026 · 19:03"),
        ];
        for (utc, label, detail) in examples {
            let time = instant(utc);
            assert_eq!(recent(time, &now), label);
            assert_eq!(snapshot(time.as_second(), &now), detail);
        }
        assert_eq!(snapshot(i64::MAX, &now), "Fecha desconocida");
    }
}
