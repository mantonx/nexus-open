//! What the strip has taught its owner (`nexus_core::engine::Learning`):
//! how many page names have stood their held time, how often and when the
//! layout hint has, and whether the owner has opened the layout picker,
//! which ends the hint. Kept in a small file beside the store, not in it:
//! it is no setting and no part of a layout, so it has no place in the
//! store's tables, its undo history or an export, and keeping it there
//! would take a schema change (a store a newer schema has touched is
//! refused by an older nexusd). Deleting the file shows the hints again.
//!
//! Until 2026-12-24 the hint showed once ever, and the file said only
//! `layout_hint = true`, for an owner who had seen it and for one who had
//! opened the picker alike. Such a file is read as the hint seen once,
//! when unknown, and the picker not known to be opened, so the hint is due
//! again: an owner who saw it and never used it is who it is for, and one
//! who knows the picker ends it by opening it once more. `layout_hint` is
//! still written, so an older nexusd reads this file as it always has: it
//! ignores the newer keys, and drops them if it writes the file itself.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use nexus_core::engine::Learning;

/// The file beside the store at `store`: `nexusd.db` keeps it in
/// `nexusd.learned`. A daemon given its own `--db` (the capture rig, a
/// demo) keeps its own.
pub fn path_for(store: &Path) -> PathBuf {
    store.with_extension("learned")
}

/// What the file at `path` holds. Missing, the owner is new; unreadable or
/// garbled, the same (a hint shown twice is the lesser harm), and the
/// reason is returned to be logged.
pub fn load(path: &Path) -> (Learning, Option<String>) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Learning::NEW, None),
        Err(e) => return (Learning::NEW, Some(e.to_string())),
    };
    match parse(&text) {
        Ok(learning) => (learning, None),
        Err(e) => (Learning::NEW, Some(e)),
    }
}

fn parse(text: &str) -> Result<Learning, String> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let count = |key: &str| match table.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_integer()
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or(format!("{key} is not a count")),
    };
    let flag = |key: &str| match table.get(key) {
        None => Ok(false),
        Some(v) => v.as_bool().ok_or(format!("{key} is not true or false")),
    };
    let hinted_at = match table.get("layout_hint_at") {
        None => None,
        Some(v) => Some(v.as_integer().ok_or("layout_hint_at is not a time")?),
    };
    // The older form says only that it was shown.
    let shown = u32::from(flag("layout_hint")?);
    Ok(Learning {
        page_names: count("page_names")?.unwrap_or(0),
        layout_hints: count("layout_hints")?.unwrap_or(shown),
        hinted_at,
        picker_opened: flag("picker_opened")?,
    })
}

fn text(learning: Learning) -> String {
    let Learning {
        page_names,
        layout_hints,
        hinted_at,
        picker_opened,
    } = learning;
    // For an older nexusd, which shows the hint once: not again once it
    // has been seen or is not needed.
    let layout_hint = layout_hints > 0 || picker_opened;
    let at = hinted_at.map_or(String::new(), |at| format!("layout_hint_at = {at}\n"));
    format!(
        "# What the strip has shown its owner, kept by nexusd. Delete this\n\
         # file to see the page names held and the layout hint again.\n\
         page_names = {page_names}\n\
         layout_hint = {layout_hint}\n\
         layout_hints = {layout_hints}\n\
         {at}\
         picker_opened = {picker_opened}\n"
    )
}

/// Writes `learning` to `path`, whole or not at all: to a file beside it,
/// then renamed over it.
pub fn save(path: &Path, learning: Learning) -> io::Result<()> {
    let part = path.with_extension("learned.part");
    fs::write(&part, text(learning))?;
    fs::rename(&part, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("nexusd-learned-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn it_lives_beside_the_store() {
        let p = path_for(Path::new("/home/me/.local/state/nexusd/nexusd.db"));
        assert_eq!(p, Path::new("/home/me/.local/state/nexusd/nexusd.learned"));
    }

    #[test]
    fn missing_is_new_and_what_is_saved_comes_back() {
        let path = path_for(&scratch("round").join("nexusd.db"));
        assert_eq!(load(&path), (Learning::NEW, None));
        let learned = Learning {
            page_names: 7,
            layout_hints: 3,
            hinted_at: Some(1_798_000_000),
            picker_opened: true,
        };
        save(&path, learned).unwrap();
        assert_eq!(load(&path), (learned, None));
        assert!(!path.with_extension("learned.part").exists(), "renamed");
        save(&path, Learning::NEW).unwrap();
        assert_eq!(load(&path), (Learning::NEW, None), "replaced");
    }

    #[test]
    fn a_garbled_file_counts_as_new_and_says_why() {
        let path = scratch("garbled").join("nexusd.learned");
        fs::write(&path, "page_names = -3\n").unwrap();
        let (learning, why) = load(&path);
        assert_eq!(learning, Learning::NEW);
        assert!(why.is_some_and(|w| w.contains("page_names")));
        fs::write(&path, "page_names = \n").unwrap();
        assert!(load(&path).1.is_some());
        // A key it does not know, or one left out, is no error.
        fs::write(&path, "picker_opened = true\nlater = 1\n").unwrap();
        let known = Learning {
            picker_opened: true,
            ..Learning::NEW
        };
        assert_eq!(load(&path), (known, None));
        for bad in [
            "layout_hint = 1",
            "layout_hints = -1",
            "layout_hint_at = \"noon\"",
            "picker_opened = 1",
        ] {
            fs::write(&path, bad).unwrap();
            let (learning, why) = load(&path);
            assert_eq!(learning, Learning::NEW, "{bad}");
            let key = bad.split(' ').next().unwrap();
            assert!(why.is_some_and(|w| w.contains(key)), "{bad}");
        }
    }

    /// A file from before the hint repeated. Shown, or the picker opened,
    /// it does not say which: the hint seen once, and due, never "the
    /// owner knows the picker". Not shown: a new owner, their page names
    /// kept.
    #[test]
    fn an_older_file_means_the_hint_was_seen_once() {
        let old = |hint: bool| {
            format!(
                "# What the strip has shown its owner, kept by nexusd. Delete this\n\
                 # file to see the page names held and the layout hint again.\n\
                 page_names = 20\nlayout_hint = {hint}\n"
            )
        };
        let seen = parse(&old(true)).unwrap();
        let want = Learning {
            page_names: 20,
            layout_hints: 1,
            hinted_at: None,
            picker_opened: false,
        };
        assert_eq!(seen, want);
        assert!(seen.hint_due(1_798_000_000));
        let unseen = parse(&old(false)).unwrap();
        assert_eq!((unseen.page_names, unseen.layout_hints), (20, 0));
        assert!(unseen.hint_due(1_798_000_000));
    }

    /// What an older nexusd reads in a file written now: `page_names` a
    /// count and `layout_hint` a boolean, true once the hint has been seen
    /// or is not needed.
    #[test]
    fn an_older_nexusd_can_read_the_file() {
        let read = |learning| {
            let table: toml::Table = text(learning).parse().unwrap();
            (
                table["page_names"].as_integer().unwrap(),
                table["layout_hint"].as_bool().unwrap(),
            )
        };
        assert_eq!(read(Learning::NEW), (0, false));
        let seen = Learning {
            page_names: 4,
            layout_hints: 1,
            hinted_at: Some(1_798_000_000),
            picker_opened: false,
        };
        assert_eq!(read(seen), (4, true));
        let known = Learning {
            picker_opened: true,
            ..Learning::NEW
        };
        assert_eq!(read(known), (0, true));
    }
}
