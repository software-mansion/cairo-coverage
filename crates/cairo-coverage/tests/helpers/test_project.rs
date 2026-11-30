use assert_fs::TempDir;
use assert_fs::fixture::PathCopy;
use cairo_coverage_test_utils::read_files_from_dir;
use camino::Utf8PathBuf;
use snapbox::cmd;
use snapbox::cmd::Command as SnapboxCommand;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct TestProject {
    dir: TempDir,
    coverage_args: Vec<String>,
}

impl TestProject {
    pub fn new(test_project_name: &str) -> Self {
        let dir = TempDir::new().unwrap();

        dir.copy_from(
            format!("tests/data/{test_project_name}/"),
            &["*.toml", "*.cairo"],
        )
        .unwrap();

        set_snforge_std_version(dir.path());

        Self {
            dir,
            coverage_args: vec![],
        }
    }

    pub fn output(self) -> TestProjectOutput {
        TestProjectOutput(self)
    }

    pub fn run(self) -> TestProjectOutput {
        self.generate_trace_files()
            .run_coverage()
            .run_genhtml()
            .output()
    }

    #[cfg(feature = "allows-excluding-macros")]
    pub fn run_without_genhtml(self) -> TestProjectOutput {
        self.generate_trace_files().run_coverage().output()
    }

    pub fn coverage_args(mut self, args: &[&str]) -> Self {
        self.coverage_args = args.iter().map(ToString::to_string).collect();
        self
    }

    pub fn create_cairo_coverage_ignore(self, content: &str) -> Self {
        fs::write(self.dir.path().join(".cairo-coverage-ignore"), content).unwrap();
        self
    }

    fn generate_trace_files(self) -> Self {
        SnapboxCommand::new("snforge")
            .arg("test")
            .arg("--save-trace-data")
            .current_dir(&self.dir)
            .assert()
            .success();
        self
    }

    fn find_trace_files(&self) -> Vec<Utf8PathBuf> {
        let trace_path = self.dir.path().join("snfoundry_trace");
        read_files_from_dir(trace_path)
    }

    fn output_lcov_path(&self) -> PathBuf {
        let output_file_name = self
            .coverage_args
            .iter()
            .position(|arg| arg == "--output-path")
            .and_then(|index| self.coverage_args.get(index + 1))
            .cloned()
            .unwrap_or_else(|| "coverage.lcov".to_string());

        self.dir.path().join(output_file_name)
    }

    fn run_coverage(self) -> Self {
        let trace_files = self.find_trace_files();
        SnapboxCommand::new(cmd::cargo_bin!("cairo-coverage"))
            .arg("run")
            .args(&trace_files)
            .args(&self.coverage_args)
            .current_dir(&self.dir)
            .assert()
            .success();
        self
    }

    fn run_genhtml(self) -> Self {
        SnapboxCommand::new("genhtml")
            .arg(self.output_lcov_path())
            .arg("--output-directory")
            .arg(self.dir.path())
            .assert()
            .success();
        self
    }
}

/// Version of `snforge` used in the given directory, e.g. `0.43.0`.
fn snforge_version(dir: &Path) -> String {
    let output = Command::new("snforge")
        .arg("--version")
        .current_dir(dir)
        .output()
        .expect("failed to run `snforge --version`");
    let stdout = String::from_utf8(output.stdout).unwrap();
    stdout
        .split_whitespace()
        .nth(1)
        .unwrap_or_else(|| panic!("unexpected `snforge --version` output: {stdout}"))
        .to_string()
}

/// Pins `snforge_std` to the version of `snforge` used in the given directory, so test projects
/// work with whichever `snforge` version is compatible with the `scarb` version under test.
fn set_snforge_std_version(dir: &Path) {
    let scarb_toml = dir.join("Scarb.toml");
    let version = snforge_version(dir);
    let content = fs::read_to_string(&scarb_toml)
        .unwrap()
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("snforge_std") {
                format!("snforge_std = \"{version}\"")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(scarb_toml, content + "\n").unwrap();
}

pub struct TestProjectOutput(TestProject);

impl TestProjectOutput {
    pub fn output_same_as_in_file(&self, expected_file: &str) {
        let content = self.read_output();

        let expected = fs::read_to_string(format!("tests/expected_output/{expected_file}"))
            .unwrap()
            .replace(
                "{dir}",
                &self.0.dir.canonicalize().unwrap().display().to_string(),
            );

        assert_eq!(content, expected);
    }

    #[cfg(feature = "allows-excluding-macros")]
    pub fn assert_empty_output(self) {
        assert_eq!(self.read_output(), "");
    }

    pub fn read_output(&self) -> String {
        fs::read_to_string(self.0.output_lcov_path()).unwrap()
    }

    pub fn dir(&self) -> &TempDir {
        &self.0.dir
    }
}
