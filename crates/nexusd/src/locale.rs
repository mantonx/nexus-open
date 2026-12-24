//! The clock and temperature the person's regional settings suggest, for
//! the settings nobody has chosen yet: a new store's first layout.
//!
//! [`regional`] is the one place the system is asked. Where the system
//! keeps its regional settings as POSIX locale variables, they are read in
//! their usual precedence; where it does not, nothing is suggested until
//! its own API is read here, and the rest is shared. The mapping from a
//! region to a preference follows the Unicode CLDR data: its preferred
//! hour cycle per region (`timeData`), and the regions whose weather is
//! told in Fahrenheit (`unitPreferences`, temperature, weather).

use nexus_core::config::{ClockFormat, Settings, Temperature};

/// What the regional settings suggest; `None` where they say nothing (no
/// region, or the plain "C" locale), which keeps the built-in default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Regional {
    pub clock: Option<ClockFormat>,
    pub temperature: Option<Temperature>,
}

/// Which settings a layout's file writes itself: a written one is the
/// person's choice and is never replaced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub clock: bool,
    pub temperature: bool,
}

/// The suggestions of this system's regional settings. Read the same way
/// everywhere: a system that does not set the POSIX variables suggests
/// nothing, until its own regional settings API is read here.
pub fn regional() -> Regional {
    from_posix(|name| std::env::var(name).ok())
}

/// Puts the suggestions into `settings` wherever the file did not write
/// the setting itself.
pub fn apply(settings: &mut Settings, regional: Regional, written: Written) {
    if !written.clock
        && let Some(clock) = regional.clock
    {
        settings.clock = clock;
    }
    if !written.temperature
        && let Some(temperature) = regional.temperature
    {
        settings.temperature = temperature;
    }
}

/// Which of the two settings a layout's text writes in its `[settings]`.
pub fn written(text: &str) -> Written {
    let table: Option<toml::Table> = text.parse().ok();
    let settings = table
        .as_ref()
        .and_then(|t| t.get("settings"))
        .and_then(toml::Value::as_table);
    let has = |key| settings.is_some_and(|s| s.contains_key(key));
    Written {
        clock: has("clock"),
        temperature: has("temperature"),
    }
}

/// From POSIX locale variables, read through `var`: for each category
/// the first set and non-empty of `LC_ALL`, the category's own
/// (`LC_TIME`, `LC_MEASUREMENT`), then `LANG`.
pub fn from_posix(var: impl Fn(&str) -> Option<String>) -> Regional {
    let locale = |category: &str| {
        ["LC_ALL", category, "LANG"]
            .into_iter()
            .filter_map(&var)
            .find(|v| !v.is_empty())
    };
    let time = locale("LC_TIME");
    let measurement = locale("LC_MEASUREMENT");
    Regional {
        clock: time.as_deref().and_then(clock_for),
        temperature: measurement.as_deref().and_then(temperature_for),
    }
}

/// A POSIX locale name's language and region: "en_US.UTF-8" is
/// ("en", "US"), "sr_RS@latin" ("sr", "RS"), "es_419" ("es", "419").
/// `None` for one with no region ("de", "C", "POSIX", "C.UTF-8").
fn parts(locale: &str) -> Option<(&str, &str)> {
    let name = locale.split(['.', '@']).next()?;
    let (language, region) = name.split_once(['_', '-'])?;
    let well_formed = !language.is_empty()
        && language.chars().all(|c| c.is_ascii_alphabetic())
        && matches!(region.len(), 2 | 3)
        && region.chars().all(|c| c.is_ascii_alphanumeric());
    well_formed.then_some((language, region))
}

/// The clock a locale's region conventionally uses: CLDR's preferred
/// hour cycle is "h" (1–12) in these regions, and "H" (0–23) elsewhere.
const TWELVE_HOUR: &[&str] = &[
    "419", "AE", "AG", "AL", "AS", "AU", "BB", "BD", "BH", "BM", "BN", "BO", "BS", "BT", "CA",
    "CO", "CR", "CU", "CY", "DJ", "DM", "DO", "DZ", "EC", "EG", "EH", "ER", "ET", "FJ", "FM", "GD",
    "GH", "GM", "GR", "GT", "GU", "GY", "HK", "HN", "IN", "IQ", "JM", "JO", "KH", "KI", "KN", "KP",
    "KR", "KW", "KY", "LB", "LC", "LR", "LS", "LY", "MH", "MO", "MP", "MR", "MW", "MX", "MY", "NA",
    "NI", "NZ", "OM", "PA", "PE", "PG", "PH", "PK", "PR", "PS", "PW", "QA", "SA", "SB", "SD", "SG",
    "SL", "SO", "SS", "SV", "SY", "SZ", "TC", "TD", "TN", "TO", "TT", "TW", "UM", "US", "VC", "VE",
    "VG", "VI", "VU", "WS", "YE",
];

/// Language and region pairs whose clock differs from their region's in
/// CLDR: French in Canada and Kurdish in Syria use the 24-hour clock.
const TWENTY_FOUR_HOUR_PAIRS: &[(&str, &str)] = &[("fr", "CA"), ("ku", "SY")];

/// Regions whose weather is told in Fahrenheit: CLDR's list (the United
/// States, the Bahamas, Belize, the Cayman Islands, Puerto Rico and
/// Palau) and the other territories of the United States.
const FAHRENHEIT: &[&str] = &[
    "AS", "BS", "BZ", "GU", "KY", "MP", "PR", "PW", "UM", "US", "VI",
];

fn clock_for(locale: &str) -> Option<ClockFormat> {
    let (language, region) = parts(locale)?;
    let region = region.to_ascii_uppercase();
    let pair_24 = TWENTY_FOUR_HOUR_PAIRS
        .iter()
        .any(|(l, r)| language.eq_ignore_ascii_case(l) && *r == region);
    Some(if !pair_24 && TWELVE_HOUR.contains(&region.as_str()) {
        ClockFormat::H12
    } else {
        ClockFormat::H24
    })
}

fn temperature_for(locale: &str) -> Option<Temperature> {
    let (_, region) = parts(locale)?;
    let region = region.to_ascii_uppercase();
    Some(if FAHRENHEIT.contains(&region.as_str()) {
        Temperature::Fahrenheit
    } else {
        Temperature::Celsius
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn posix(vars: &[(&str, &str)]) -> Regional {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        from_posix(|name| vars.get(name).cloned())
    }

    fn lang(locale: &str) -> Regional {
        posix(&[("LANG", locale)])
    }

    const US: Regional = Regional {
        clock: Some(ClockFormat::H12),
        temperature: Some(Temperature::Fahrenheit),
    };
    const METRIC_24: Regional = Regional {
        clock: Some(ClockFormat::H24),
        temperature: Some(Temperature::Celsius),
    };
    const METRIC_12: Regional = Regional {
        clock: Some(ClockFormat::H12),
        temperature: Some(Temperature::Celsius),
    };

    #[test]
    fn regions_map_to_their_clock_and_temperature() {
        for (locale, want) in [
            ("en_US.UTF-8", US),
            ("es_US.UTF-8", US),
            ("en_PR", US),
            ("en_GB.UTF-8", METRIC_24),
            ("de_DE.UTF-8", METRIC_24),
            ("fr_FR.UTF-8@euro", METRIC_24),
            ("ja_JP.UTF-8", METRIC_24),
            ("pt_BR.UTF-8", METRIC_24),
            ("en_AU.UTF-8", METRIC_12),
            ("en_CA.UTF-8", METRIC_12),
            ("en_IN", METRIC_12),
            ("ko_KR.EUC-KR", METRIC_12),
            ("zh_TW.UTF-8", METRIC_12),
            ("ar_EG.UTF-8", METRIC_12),
            ("es_MX.UTF-8", METRIC_12),
            ("es_419", METRIC_12),
            // The language decides where CLDR says it does.
            ("fr_CA.UTF-8", METRIC_24),
            (
                "en_BZ",
                Regional {
                    clock: Some(ClockFormat::H24),
                    temperature: Some(Temperature::Fahrenheit),
                },
            ),
        ] {
            assert_eq!(lang(locale), want, "{locale}");
        }
    }

    #[test]
    fn a_locale_without_a_region_says_nothing() {
        for locale in [
            "C",
            "POSIX",
            "C.UTF-8",
            "de",
            "",
            "en_",
            "_US",
            "en_US_POSIX!",
        ] {
            assert_eq!(lang(locale), Regional::default(), "{locale:?}");
        }
        assert_eq!(posix(&[]), Regional::default());
    }

    #[test]
    fn variables_are_read_in_posix_precedence() {
        // LANG alone.
        assert_eq!(posix(&[("LANG", "en_US.UTF-8")]), US);
        // The category's own variable over LANG, each for its own setting.
        assert_eq!(
            posix(&[
                ("LANG", "en_US.UTF-8"),
                ("LC_TIME", "en_GB.UTF-8"),
                ("LC_MEASUREMENT", "de_DE.UTF-8"),
            ]),
            METRIC_24
        );
        assert_eq!(
            posix(&[("LANG", "de_DE.UTF-8"), ("LC_TIME", "en_US.UTF-8")]),
            Regional {
                clock: Some(ClockFormat::H12),
                temperature: Some(Temperature::Celsius),
            }
        );
        // LC_ALL over both.
        assert_eq!(
            posix(&[
                ("LANG", "en_US.UTF-8"),
                ("LC_TIME", "en_US.UTF-8"),
                ("LC_MEASUREMENT", "en_US.UTF-8"),
                ("LC_ALL", "de_DE.UTF-8"),
            ]),
            METRIC_24
        );
        // A variable set but empty counts as unset.
        assert_eq!(posix(&[("LC_ALL", ""), ("LANG", "en_US.UTF-8")]), US);
        // "C" in LC_ALL wins, and says nothing.
        assert_eq!(
            posix(&[("LC_ALL", "C"), ("LANG", "en_US.UTF-8")]),
            Regional::default()
        );
    }

    #[test]
    fn a_suggestion_never_replaces_a_written_setting() {
        let base = Settings::default();
        let mut s = base.clone();
        apply(&mut s, US, Written::default());
        assert_eq!(
            (s.clock, s.temperature),
            (ClockFormat::H12, Temperature::Fahrenheit)
        );
        let mut s = base.clone();
        let both = Written {
            clock: true,
            temperature: true,
        };
        apply(&mut s, US, both);
        assert_eq!(s, base);
        let mut s = base.clone();
        apply(
            &mut s,
            US,
            Written {
                clock: true,
                temperature: false,
            },
        );
        assert_eq!(
            (s.clock, s.temperature),
            (ClockFormat::H24, Temperature::Fahrenheit)
        );
        // Saying nothing changes nothing.
        let mut s = base.clone();
        apply(&mut s, Regional::default(), Written::default());
        assert_eq!(s, base);
    }

    #[test]
    fn a_file_writes_what_its_settings_table_holds() {
        assert_eq!(written("[[page]]\nname = \"A\"\n"), Written::default());
        assert_eq!(
            written("[settings]\nclock = \"12h\"\n"),
            Written {
                clock: true,
                temperature: false,
            }
        );
        assert_eq!(
            written("[settings]\ntemperature = \"celsius\"\nclock = \"24h\"\n"),
            Written {
                clock: true,
                temperature: true,
            }
        );
        // A commented-out line is not written.
        assert_eq!(
            written("[settings]\n# clock = \"12h\"\n"),
            Written::default()
        );
    }
}
