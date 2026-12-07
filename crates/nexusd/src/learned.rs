//! What the strip has taught its owner (`nexus_core::engine::Learning`):
//! how many page names have stood their held time, and whether the layout
//! hint has been seen. Kept in a small file beside the store, not in it:
//! it is no setting and no part of a layout, so it has no place in the
//! store's tables, its undo history or an export, and keeping it there
//! would take a schema change (a store a newer schema has touched is
//! refused by an older nexusd). Deleting the file shows the hints again.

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
    let page_names = match table.get("page_names") {
        None => 0,
        Some(v) => v
            .as_integer()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("page_names is not a count")?,
    };
    let layout_hint = match table.get("layout_hint") {
        None => false,
        Some(v) => v.as_bool().ok_or("layout_hint is not true or false")?,
    };
    Ok(Learning {
        page_names,
        layout_hint,
    })
}

fn text(learning: Learning) -> String {
    format!(
        "# What the strip has shown its owner, kept by nexusd. Delete this\n\
         # file to see the page names held and the layout hint again.\n\
         page_names = {}\n\
         layout_hint = {}\n",
        learning.page_names, learning.layout_hint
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
            layout_hint: true,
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
        fs::write(&path, "layout_hint = true\nlater = 1\n").unwrap();
        let (learning, why) = load(&path);
        assert_eq!(
            (learning.page_names, learning.layout_hint, why),
            (0, true, None)
        );
    }
}
