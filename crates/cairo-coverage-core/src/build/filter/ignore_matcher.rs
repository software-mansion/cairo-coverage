use anyhow::{Error, Result};
use camino::{Utf8Path, Utf8PathBuf};
use ignore::Match;
use ignore::gitignore::Gitignore;

const CAIRO_COVERAGE_IGNORE: &str = ".cairo-coverage-ignore";

/// Create a new instance of the [`CairoCoverageIgnoreMatcher`] that will be based on the [`CAIRO_COVERAGE_IGNORE`] file.
pub fn build(path: &Utf8Path) -> Result<CairoCoverageIgnoreMatcher> {
    let ignore_matcher = find_ignore_file(path)
        .map(Gitignore::new)
        .map(|(ignore, error)| {
            if let Some(error) = error {
                Err(Error::from(error))
            } else {
                Ok(ignore)
            }
        })
        .transpose()?
        .unwrap_or_else(Gitignore::empty);

    Ok(CairoCoverageIgnoreMatcher(ignore_matcher))
}

/// Search for a [`CAIRO_COVERAGE_IGNORE`] file in the given directory.
fn find_ignore_file(dir: &Utf8Path) -> Option<Utf8PathBuf> {
    let candidate = dir.join(CAIRO_COVERAGE_IGNORE);
    candidate.is_file().then_some(candidate)
}

pub struct CairoCoverageIgnoreMatcher(Gitignore);

impl CairoCoverageIgnoreMatcher {
    /// Check if the given path is ignored by the [`CAIRO_COVERAGE_IGNORE`] file.
    ///
    /// Like in `.gitignore`, a path is also ignored when one of its parent directories is ignored.
    pub fn is_ignored(&self, path: &str) -> bool {
        let path = Utf8Path::new(path);
        let is_dir = path.is_dir();
        // `matched_path_or_any_parents` panics for paths outside the matcher root.
        let result = if path.starts_with(self.0.path()) {
            self.0.matched_path_or_any_parents(path, is_dir)
        } else {
            self.0.matched(path, is_dir)
        };
        matches!(result, Match::Ignore(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assert_fs::TempDir;
    use assert_fs::fixture::{FileWriteStr, PathChild};
    use cairo_coverage_test_utils::{CreateFile, Utf8PathBufConversion};

    #[test]
    fn test_finds_ignore_file_in_same_directory() {
        let temp_dir = TempDir::new().unwrap();
        let ignore_file = temp_dir
            .create_file(CAIRO_COVERAGE_IGNORE)
            .to_utf8_path_buf();

        let result = find_ignore_file(&temp_dir.to_utf8_path_buf());

        assert_eq!(result, Some(ignore_file));
    }

    #[test]
    fn test_no_ignore_file_found() {
        let temp_dir = TempDir::new().unwrap();

        let result = find_ignore_file(&temp_dir.to_utf8_path_buf());

        assert_eq!(result, None);
    }

    #[test]
    fn test_directory_pattern_ignores_files_inside_directory() {
        let temp_dir = TempDir::new().unwrap();
        temp_dir
            .child(CAIRO_COVERAGE_IGNORE)
            .write_str("simple/\nsrc/utils\n")
            .unwrap();
        let simple_add = temp_dir.create_file("src/simple/simple_add.cairo");
        let helpers = temp_dir.create_file("src/utils/helpers.cairo");
        let lib = temp_dir.create_file("src/lib.cairo");

        let matcher = build(&temp_dir.to_utf8_path_buf()).unwrap();

        assert!(matcher.is_ignored(simple_add.to_utf8_path_buf().as_str()));
        assert!(matcher.is_ignored(helpers.to_utf8_path_buf().as_str()));
        assert!(!matcher.is_ignored(lib.to_utf8_path_buf().as_str()));
    }

    #[test]
    fn test_path_outside_of_project_is_not_ignored() {
        let temp_dir = TempDir::new().unwrap();
        temp_dir
            .child(CAIRO_COVERAGE_IGNORE)
            .write_str("simple/\n")
            .unwrap();

        let matcher = build(&temp_dir.to_utf8_path_buf()).unwrap();

        assert!(!matcher.is_ignored("/somewhere/else/src/simple/simple_add.cairo"));
    }
}
