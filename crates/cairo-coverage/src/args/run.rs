use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;
use clap::{Parser, ValueEnum};

/// Arguments accepted by the `run` subcommand.
#[derive(Parser, Debug)]
pub struct RunArgs {
    /// Paths to the .json files with trace data.
    #[arg(value_parser = parse_trace_file, num_args = 1.., required = true)]
    pub trace_files: Vec<Utf8PathBuf>,

    /// Path to the output file.
    #[arg(short, long, default_value = "coverage.lcov")]
    pub output_path: Utf8PathBuf,

    /// Include additional components in the coverage report.
    #[arg(long, short, num_args = 0.., default_value = "macros", requires = "unstable")]
    pub include: Vec<IncludedComponent>,

    /// If set, the hit count of the lines will not be truncated to 1.
    #[arg(long, requires = "unstable")]
    pub no_truncation: bool,

    /// If set, the unstable features are enabled.
    #[arg(long)]
    pub unstable: bool,

    /// Path to the project directory. If not provided, the project directory is inferred using `scarb metadata`.
    #[arg(value_parser = parse_project_path, long)]
    pub project_path: Option<Utf8PathBuf>,
}

/// Additional components that can be included in the coverage report.
#[derive(ValueEnum, Debug, Clone, Eq, PartialEq)]
pub enum IncludedComponent {
    /// Run coverage on macros and generated code by them. This includes inline macros, attribute macros, and derive macros.
    Macros,
}

fn parse_trace_file(path: &str) -> Result<Utf8PathBuf> {
    let trace_file = Utf8PathBuf::from(path);

    ensure!(trace_file.exists(), "trace file does not exist");
    ensure!(trace_file.is_file(), "trace file is not a file");
    ensure!(
        matches!(trace_file.extension(), Some("json")),
        "trace file must have a JSON extension"
    );

    Ok(trace_file)
}

fn parse_project_path(path: &str) -> Result<Utf8PathBuf> {
    let project_path = Utf8PathBuf::from(path);

    ensure!(project_path.exists(), "project path does not exist");
    ensure!(project_path.is_dir(), "project path is not a directory");

    // Source file paths in the debug info are absolute and canonical (like the workspace root
    // returned by `scarb metadata`), so a relative path such as `.` or `../my_project` has to be
    // resolved the same way. Otherwise project files and `.cairo-coverage-ignore` patterns
    // would not be matched correctly.
    project_path
        .canonicalize_utf8()
        .context("failed to resolve project path")
}
