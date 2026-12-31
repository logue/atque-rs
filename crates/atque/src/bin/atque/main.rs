//! The `atque` command: splits, merges and checks scenarios on disk.

mod files;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use atque::encoding::TextEncoding;
use atque::lint::{self, Severity};
use atque::scenario::{self, Files, MergeOptions, PictureMode, Warning};
use clap::{Parser, Subcommand, ValueEnum};

/// Splits and merges Marathon / Aleph One scenarios.
#[derive(Debug, Parser)]
#[command(name = "atque", version, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// What to do.
#[derive(Debug, Subcommand)]
enum Command {
    /// Split a scenario or images file into a folder of editable files
    Split {
        /// Scenario file, such as Map.sceA
        scenario: PathBuf,
        /// Folder to create. It may exist if it is empty
        folder: PathBuf,
        /// Encoding of the text in the scenario
        #[arg(long, value_enum, default_value_t = SourceEncoding::Auto)]
        encoding: SourceEncoding,
    },
    /// Merge a folder into a scenario file
    Merge {
        /// Folder made by a split
        folder: PathBuf,
        /// Scenario file to write
        scenario: PathBuf,
        /// Encoding for the text in the scenario [default: the one in
        /// atque.toml, or shift-jis]
        #[arg(long, value_enum)]
        target_encoding: Option<TargetEncoding>,
        /// How to store PNG pictures [default: unchanged pictures as they were,
        /// others by the mode in atque.toml, or legacy]
        #[arg(long, value_enum)]
        pictures: Option<Pictures>,
        /// Replace the scenario file if it exists
        #[arg(short, long)]
        force: bool,
    },
    /// Find mistakes in the terminals of a folder, without changing anything
    ///
    /// Fails only for mistakes that keep the folder from being merged.
    Lint {
        /// Folder made by a split, or one .term.txt file
        path: PathBuf,
        /// Encoding for the text in the scenario [default: the one in
        /// atque.toml, or shift-jis]
        #[arg(long, value_enum)]
        target_encoding: Option<TargetEncoding>,
    },
}

/// Encodings that a scenario can be read in.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum SourceEncoding {
    /// Tell UTF-8 and Shift_JIS apart
    Auto,
    /// Japanese scenarios
    #[value(alias = "mac-japanese")]
    ShiftJis,
    /// English and other Western scenarios
    MacRoman,
    /// Scenarios with UTF-8 text
    #[value(name = "utf-8", alias = "utf8")]
    Utf8,
}

impl SourceEncoding {
    /// Returns the encoding, or `None` to detect it.
    fn get(self) -> Option<TextEncoding> {
        match self {
            Self::Auto => None,
            Self::ShiftJis => Some(TextEncoding::ShiftJis),
            Self::MacRoman => Some(TextEncoding::MacRoman),
            Self::Utf8 => Some(TextEncoding::Utf8),
        }
    }
}

/// Encodings that the games can read.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum TargetEncoding {
    /// Japanese scenarios
    #[value(alias = "mac-japanese")]
    ShiftJis,
    /// English and other Western scenarios
    MacRoman,
}

impl From<TargetEncoding> for TextEncoding {
    fn from(encoding: TargetEncoding) -> Self {
        match encoding {
            TargetEncoding::ShiftJis => Self::ShiftJis,
            TargetEncoding::MacRoman => Self::MacRoman,
        }
    }
}

/// Ways to store pictures.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Pictures {
    /// Convert to PICT bitmaps, for every version of the game
    Legacy,
    /// Embed the PNG files, for Aleph One only
    Embed,
}

impl From<Pictures> for PictureMode {
    fn from(pictures: Pictures) -> Self {
        match pictures {
            Pictures::Legacy => Self::Legacy,
            Pictures::Embed => Self::Embed,
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Runs a command.
///
/// # Returns
///
/// A line that says what was done.
///
/// # Errors
///
/// The message to show.
fn run(command: Command) -> Result<String, Box<dyn Error>> {
    match command {
        Command::Split {
            scenario,
            folder,
            encoding,
        } => {
            files::check_new_folder(&folder)?;
            let data = files::read(&scenario)?;
            let split = scenario::split(&data, encoding.get())
                .map_err(|error| format!("{}: {error}", scenario.display()))?;
            files::write_folder(&folder, &split.files)?;
            show(&split.warnings);
            let count = split.files.len();
            Ok(format!("Wrote {count} files to {}", folder.display()))
        }
        Command::Merge {
            folder,
            scenario,
            target_encoding,
            pictures,
            force,
        } => {
            files::check_new_file(&scenario, force)?;
            let files = files::read_folder(&folder)?;
            let options = MergeOptions {
                encoding: target_encoding.map(Into::into),
                pictures: pictures.map(Into::into),
            };
            let merged = scenario::merge(&files, options)?;
            files::write_file(&scenario, &merged.data)?;
            show(&merged.warnings);
            let size = merged.data.len();
            Ok(format!("Wrote {} ({size} bytes)", scenario.display()))
        }
        Command::Lint {
            path,
            target_encoding,
        } => lint(&path, target_encoding.map(Into::into)),
    }
}

/// Checks a folder or file and prints the findings, one per line.
fn lint(path: &Path, encoding: Option<TextEncoding>) -> Result<String, Box<dyn Error>> {
    let is_folder = path.is_dir();
    let files = if is_folder {
        files::read_folder(path)?
    } else {
        // The name does not matter for a file that was named explicitly.
        Files::from([("file.term.txt".to_owned(), files::read(path)?)])
    };
    let mut findings = lint::check(&files, encoding)?;
    for finding in &mut findings {
        // From the current folder, so that a terminal can open it.
        let path = if is_folder {
            path.join(&finding.path)
        } else {
            path.to_owned()
        };
        finding.path = path.display().to_string();
        println!("{finding}");
    }
    let errors = findings
        .iter()
        .filter(|finding| finding.severity() == Severity::Error)
        .count();
    let summary = format!("{errors} errors, {} warnings", findings.len() - errors);
    if errors > 0 {
        Err(summary.into())
    } else {
        Ok(summary)
    }
}

/// Prints warnings to the standard error.
fn show(warnings: &[Warning]) {
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn arguments_are_consistent() {
        Cli::command().debug_assert();
    }
}
