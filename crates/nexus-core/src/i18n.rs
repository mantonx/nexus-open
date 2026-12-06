//! Text marked for translation.
//!
//! Every word a person reads that is written in Rust (on the strip, in the
//! settings window, from the doctor and `nexusctl`) goes through one of
//! these macros, so `scripts/i18n/extract.sh` finds it with `xgettext` and
//! puts it in the same catalogue as the window's `@tr()` strings: the
//! gettext domain [`DOMAIN`].
//!
//! - `tr!("Lost")`: a `&'static str`.
//! - `tr!("Lost {time}", time = t)`: a `String`. A sentence with values in
//!   it is one string with named placeholders, never pieces joined, so a
//!   translation can put the words in its own order. Every placeholder is
//!   given its value by name.
//! - `trc!("weather", "Dry")`: with a context, for a short word whose
//!   meaning the words around it would otherwise give.
//! - `trn!("{n} page", "{n} pages", n, n = n)`: the form for a count.
//! - `tr_noop!("CPU temperature")`: marked, but kept in English here,
//!   because the text is stored or compared as it is; it is translated
//!   where it is shown.
//!
//! A comment starting `Translators:` goes into the catalogue with the
//! string when it ends on the line just before the string's own line:
//! inside the macro's parentheses if the string starts a line of its own.
//!
//! The macros must be written bare (`tr!`, after `use nexus_core::tr;`),
//! never by path (`nexus_core::tr!`), or the extractor does not see them;
//! `tests/i18n.rs` holds every crate to that.
//!
//! No translations exist yet, so each macro gives the English as it is
//! written, at no cost and with no state: `tr!("Lost")` is the literal and
//! `tr!("Lost {time}", time = t)` is `format!("Lost {time}", time = t)`.
//! When a language is added, its lookup goes in these macros, and English
//! stays what is shown when nothing is found.

/// The gettext domain of every marked string, Rust and Slint alike.
/// `slint-build` names the window's domain after its crate, `nexus-ui`,
/// and offers no way to choose another, so the Rust strings join it.
pub const DOMAIN: &str = "nexus-ui";

/// True if `text` holds no `{`, so it needs no values. `tr!` checks it
/// when compiling: a placeholder given no value would otherwise reach the
/// screen as written.
#[doc(hidden)]
pub const fn no_placeholder(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            return false;
        }
        i += 1;
    }
    true
}

/// Text to translate: `tr!("Lost")` is a `&'static str`, and
/// `tr!("Lost {time}", time = t)` a `String` with each named placeholder
/// filled. See the module documentation.
///
/// A placeholder with no value is refused when compiling:
///
/// ```compile_fail
/// use nexus_core::tr;
/// let shown = tr!("Lost {time}");
/// ```
#[macro_export]
macro_rules! tr {
    ($msgid:literal $(,)?) => {{
        const _: () = assert!(
            $crate::i18n::no_placeholder($msgid),
            "a placeholder needs its value: tr!(\"… {{name}} …\", name = value)"
        );
        $msgid
    }};
    ($msgid:literal, $($name:ident = $value:expr),+ $(,)?) => {
        ::std::format!($msgid, $($name = $value),+)
    };
}

/// Text to translate, with a context for the translator:
/// `trc!("weather", "Dry")`. Otherwise as `tr!`.
#[macro_export]
macro_rules! trc {
    ($context:literal, $msgid:literal $(,)?) => {{
        let _: &str = $context;
        $crate::tr!($msgid)
    }};
    ($context:literal, $msgid:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        let _: &str = $context;
        $crate::tr!($msgid, $($name = $value),+)
    }};
}

/// Text to translate whose form depends on a count:
/// `trn!("{n} page", "{n} pages", n, n = n)`. Always a `String`. Either
/// form may leave out a placeholder the other uses ("One page").
#[macro_export]
macro_rules! trn {
    ($one:literal, $other:literal, $n:expr $(, $name:ident = $value:expr)* $(,)?) => {{
        let count = $n;
        $(
            #[allow(clippy::redundant_locals)]
            let $name = $value;
        )*
        if count == 1 {
            ::std::format!($one)
        } else {
            ::std::format!($other)
        }
    }};
}

/// Text marked for translation but kept in English here, because it is
/// stored or compared as it is; it is translated where it is shown.
#[macro_export]
macro_rules! tr_noop {
    ($msgid:literal $(,)?) => {
        $msgid
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn english_is_the_text_as_written() {
        let lost: &'static str = tr!("Lost");
        assert_eq!(lost, "Lost");
        let t = " 10:41 ";
        assert_eq!(tr!("Lost {time}", time = t.trim()), "Lost 10:41");
        assert_eq!(
            tr!("{label} is too hot", label = "CPU"),
            format!("{} is too hot", "CPU")
        );
        assert_eq!(trc!("weather", "Dry"), "Dry");
        assert_eq!(trc!("strip", "Lost {time}", time = 5), "Lost 5");
        assert_eq!(tr_noop!("CPU temperature"), "CPU temperature");
    }

    #[test]
    fn a_count_picks_its_form() {
        let forms = |n: usize| trn!("One page", "{n} pages", n, n = n);
        assert_eq!(forms(1), "One page");
        assert_eq!(forms(0), "0 pages");
        assert_eq!(forms(3), "3 pages");
        // The count is read once, before the values are.
        let mut asked = 0;
        let mut count = || {
            asked += 1;
            2
        };
        assert_eq!(trn!("{n} key", "{n} keys", count(), n = 2), "2 keys");
        assert_eq!(asked, 1);
    }

    #[test]
    fn placeholders_are_found() {
        assert!(super::no_placeholder("Lost"));
        assert!(!super::no_placeholder("Lost {time}"));
    }
}
