use crate::db::Db;
use crate::note::Note;
use crate::{Result, parse};
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Paths {
    new: Vec<PathBuf>,
    modified: Vec<PathBuf>,
    deleted: Vec<PathBuf>,
    undecided: Vec<PathBuf>,
    current_state: HashMap<String, u64>,
    ignore: Vec<Regex>,
}

impl Paths {
    pub(crate) fn go(db: &Db) -> Result<(Vec<String>, Vec<Note>, Vec<String>)> {
        let mut paths = Self::default();
        paths.ignore = Self::load_ignore(&db.notes_path);
        paths.add_from_dir(&db.notes_path, &db.notes_path);
        paths.current_state = db.get_hashes()?;
        Ok(paths.process())
    }

    fn add_from_dir(&mut self, root: &Path, dir: &Path) {
        let dir_name = dir.file_name().and_then(|x| x.to_str()).unwrap_or("");
        if dir_name == ".git" || dir_name == "templates" || self.is_ignored(root, dir) {
            return;
        }

        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                self.add_from_dir(root, &path);
            } else if path.extension().is_some_and(|extension| extension == "md")
                && !self.is_ignored(root, &path)
            {
                self.undecided.push(path);
            }
        }
    }

    fn is_ignored(&self, root: &Path, path: &Path) -> bool {
        let relative = path.strip_prefix(root).unwrap_or(path);
        let relative = relative.to_string_lossy().replace('\\', "/");
        self.ignore.iter().any(|pattern| pattern.is_match(&relative))
    }

    /// Read `.meshignore` from the vault root. One path per line, relative to the
/// vault root; `#` comments and blank lines are skipped. A trailing `/` means
/// the directory and everything below it. `*` and `?` are wildcards that do
/// not cross `/`, `**` crosses directories.
fn load_ignore(root: &Path) -> Vec<Regex> {
    let Ok(text) = fs::read_to_string(root.join(".meshignore")) else {
        return Vec::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let is_dir = line.ends_with('/');
            let pattern = line.trim_end_matches('/').trim_start_matches('/');
            let mut source = String::from("^");
            let mut chars = pattern.chars().peekable();
            while let Some(ch) = chars.next() {
                match ch {
                    '*' if chars.peek() == Some(&'*') => {
                        chars.next();
                        source.push_str(".*");
                    }
                    '*' => source.push_str("[^/]*"),
                    '?' => source.push_str("[^/]"),
                    _ => source.push_str(&regex::escape(&ch.to_string())),
                }
            }
            if is_dir {
                source.push_str("(/|$)");
            } else {
                source.push('$');
            }
            Regex::new(&source).ok()
        })
        .collect()
}

    fn process(&mut self) -> (Vec<String>, Vec<Note>, Vec<String>) {
        while let Some(path) = self.undecided.pop() {
            let key = path.to_str().unwrap_or("");
            match self.current_state.remove(key) {
                Some(previous_hash)
                    if fs::File::open(&path)
                        .and_then(|file| rapidhash::v3::rapidhash_v3_file(&file))
                        .is_ok_and(|hash| hash != previous_hash) =>
                {
                    self.modified.push(path);
                }
                Some(_) => {}
                None => self.new.push(path),
            }
        }

        self.deleted = self.current_state.keys().map(PathBuf::from).collect();

        let mut message = vec!["Updated Index: ".to_string()];
        message.extend(
            self.modified
                .iter()
                .map(|path| format!("Modified: {}", path.display())),
        );
        message.extend(
            self.new
                .iter()
                .map(|path| format!("New: {}", path.display())),
        );
        message.extend(
            self.deleted
                .iter()
                .map(|path| format!("Deleted: {}", path.display())),
        );

        let to_delete = self
            .modified
            .iter()
            .chain(&self.deleted)
            .filter_map(|path| path.to_str())
            .map(str::to_owned)
            .collect();
        let to_create = self
            .modified
            .iter()
            .chain(&self.new)
            .filter_map(|path| process_file(path).ok())
            .collect();

        (to_delete, to_create, message)
    }
}

fn process_file(path: &Path) -> Result<Note> {
    let mut file = fs::File::open(path)?;
    let hash = rapidhash::v3::rapidhash_v3_file(&file)?;
    let modified = file.metadata()?.modified()?;

    // `rapidhash_v3_file` consumed the file, so rewind it rather than opening
    // the same path a second time.
    file.seek(SeekFrom::Start(0))?;
    let reader = io::BufReader::new(file);

    Ok(
        parse::parse_note(parse::LinesIter::File(reader.lines()))?.add_file_data(
            path.to_path_buf(),
            hash,
            modified,
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use std::fs;

    #[test]
    fn scans_markdown_and_skips_special_dirs() {
        let base = std::env::temp_dir().join(format!(
            "mesh-file-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let notes = base.join("notes");
        fs::create_dir_all(notes.join(".git")).unwrap();
        fs::create_dir_all(notes.join("templates")).unwrap();
        fs::create_dir_all(notes.join("sub")).unwrap();
        fs::write(notes.join(".git").join("skip.md"), "x").unwrap();
        fs::write(notes.join("templates").join("skip.md"), "x").unwrap();
        fs::write(notes.join("root.md"), "x").unwrap();
        fs::write(notes.join("sub").join("nested.md"), "x").unwrap();
        fs::write(notes.join("ignore.txt"), "x").unwrap();

        let db_path = base.join("test.duckdb");
        fs::create_dir_all(db_path.parent().unwrap()).unwrap();
        let db = Db::init(&notes, &db_path).unwrap();
        let (to_delete, to_create, _msg) = Paths::go(&db).unwrap();
        assert!(to_delete.is_empty());
        assert_eq!(to_create.len(), 2);
    }

    #[test]
    fn skips_paths_listed_in_meshignore() {
        let base = std::env::temp_dir().join(format!(
            "mesh-ignore-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(base.join("docs")).unwrap();
        fs::create_dir_all(base.join("sources")).unwrap();
        fs::write(
            base.join(".meshignore"),
            "# documentation\nAGENTS.md\ndocs/\n",
        )
        .unwrap();
        fs::write(base.join("AGENTS.md"), "[[id|Title]]\n").unwrap();
        fs::write(base.join("docs/mesh.md"), "# Docs\n").unwrap();
        fs::write(base.join("sources/s_one.md"), "---\nid: s_one\n---\n# One\n").unwrap();

        let db_path = base.join("test.duckdb");
        fs::create_dir_all(db_path.parent().unwrap()).unwrap();
        let db = Db::init(&base, &db_path).unwrap();
        let (to_delete, to_create, _msg) = Paths::go(&db).unwrap();
        assert!(to_delete.is_empty());
        assert_eq!(to_create.len(), 1);
        let path = to_create[0].path.as_deref().unwrap();
        assert_eq!(path, base.join("sources/s_one.md").as_path());
    }
}
