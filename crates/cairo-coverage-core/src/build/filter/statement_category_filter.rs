use crate::args::IncludedComponent;
use crate::build::filter::ignore_matcher::CairoCoverageIgnoreMatcher;
use crate::build::filter::libfuncs;
use crate::build::filter::libfuncs::NOT_RELIABLE_LIBFUNCS;
use crate::loading::enriched_program::EnrichedProgram;
use cairo_annotations::annotations::coverage::SourceFileFullPath;
use cairo_annotations::annotations::profiler::FunctionName;
use cairo_lang_sierra::program::StatementIdx;
use camino::{Utf8Path, Utf8PathBuf};
use std::collections::{HashMap, HashSet};

/// Suffix that `snforge_std` appends to the name of the generated wrapper of a test function.
const SNFORGE_TEST_WRAPPER_SUFFIX: &str = "__snforge_internal_test_generated";

/// Statement category filter that is used to filter out statements that should not be included in the coverage report.
/// `included_components` and `ignore_matcher` are references to reduce the amount of data that needs to be copied.
pub struct StatementCategoryFilter<'a> {
    user_project_path: Utf8PathBuf,
    included_components: &'a [IncludedComponent],
    test_functions: HashSet<FunctionName>,
    ignore_matcher: &'a CairoCoverageIgnoreMatcher,
    libfunc_names_by_idx: HashMap<StatementIdx, String>,
}

/// Build a new instance of the [`StatementCategoryFilter`] based on the given parameters.
pub fn build<'a>(
    user_project_path: &Utf8PathBuf,
    included_components: &'a [IncludedComponent],
    ignore_matcher: &'a CairoCoverageIgnoreMatcher,
    enriched_program: &EnrichedProgram,
) -> StatementCategoryFilter<'a> {
    let test_functions = enriched_program
        .test_executables
        .iter()
        .map(ToString::to_string)
        .flat_map(|executable| {
            // Since `snforge_std` 0.50.0 the test executable is a generated wrapper
            // that calls the actual test function, so we need to filter out both.
            let wrapped_test_function = executable
                .strip_suffix(SNFORGE_TEST_WRAPPER_SUFFIX)
                .map(ToString::to_string);
            std::iter::once(executable).chain(wrapped_test_function)
        })
        .map(FunctionName)
        .collect();

    let user_project_path = user_project_path.clone();
    let libfunc_names_by_idx = libfuncs::build_names_map(&enriched_program.program);

    StatementCategoryFilter {
        user_project_path,
        included_components,
        test_functions,
        ignore_matcher,
        libfunc_names_by_idx,
    }
}

impl StatementCategoryFilter<'_> {
    /// Check if statement with the given index should be included in the coverage report.
    pub fn should_include(
        &self,
        idx: StatementIdx,
        function_name: &FunctionName,
        source_file_full_path: &SourceFileFullPath,
        is_macro: bool,
    ) -> bool {
        self.is_allowed_macro(function_name, is_macro)
            && self.is_user_function(source_file_full_path)
            && self.is_reliable_libfunc(idx)
            && self.is_not_ignored(source_file_full_path)
    }

    fn is_allowed_macro(&self, function_name: &FunctionName, is_macro: bool) -> bool {
        if self.test_functions.contains(function_name) {
            self.included_components
                .contains(&IncludedComponent::TestFunctions)
        } else if is_macro {
            self.included_components
                .contains(&IncludedComponent::Macros)
        } else {
            true
        }
    }

    /// A file belongs to the user project only if it is located inside the project directory.
    /// The comparison is done per path component, so `/work/token` does not match `/work/token_utils`.
    fn is_user_function(&self, source_file_full_path: &SourceFileFullPath) -> bool {
        Utf8Path::new(&source_file_full_path.0).starts_with(&self.user_project_path)
    }

    fn is_reliable_libfunc(&self, idx: StatementIdx) -> bool {
        !self
            .libfunc_names_by_idx
            .get(&idx)
            .is_some_and(|libfunc_name| NOT_RELIABLE_LIBFUNCS.contains(libfunc_name))
    }

    fn is_not_ignored(&self, source_file_full_path: &SourceFileFullPath) -> bool {
        !self.ignore_matcher.is_ignored(&source_file_full_path.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::filter::ignore_matcher;

    fn filter_for<'a>(
        user_project_path: &str,
        ignore_matcher: &'a CairoCoverageIgnoreMatcher,
    ) -> StatementCategoryFilter<'a> {
        StatementCategoryFilter {
            user_project_path: Utf8PathBuf::from(user_project_path),
            included_components: &[],
            test_functions: HashSet::new(),
            ignore_matcher,
            libfunc_names_by_idx: HashMap::new(),
        }
    }

    fn path(path: &str) -> SourceFileFullPath {
        SourceFileFullPath(path.to_string())
    }

    #[test]
    fn test_file_inside_project_is_user_function() {
        let ignore_matcher = ignore_matcher::build(Utf8Path::new("/nonexistent")).unwrap();
        let filter = filter_for("/work/token", &ignore_matcher);

        assert!(filter.is_user_function(&path("/work/token/src/lib.cairo")));
    }

    #[test]
    fn test_sibling_directory_with_common_prefix_is_not_user_function() {
        let ignore_matcher = ignore_matcher::build(Utf8Path::new("/nonexistent")).unwrap();
        let filter = filter_for("/work/token", &ignore_matcher);

        assert!(!filter.is_user_function(&path("/work/token_utils/src/lib.cairo")));
        assert!(!filter.is_user_function(&path("/work/token-v2/src/lib.cairo")));
    }

    #[test]
    fn test_path_containing_project_path_elsewhere_is_not_user_function() {
        let ignore_matcher = ignore_matcher::build(Utf8Path::new("/nonexistent")).unwrap();
        let filter = filter_for("/work/token", &ignore_matcher);

        assert!(!filter.is_user_function(&path(
            "/home/user/.cache/scarb/registry/git/checkouts/x/work/token/src/lib.cairo"
        )));
    }
}
