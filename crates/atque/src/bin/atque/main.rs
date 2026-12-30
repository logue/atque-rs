//! The `atque` command: splits and merges scenarios on disk.

mod files;

use std::path::PathBuf;
use std::process::ExitCode;

use atque::encoding::TextEncoding;
use atque::scenario::{self, Warning};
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
        /// Replace the scenario file if it exists
        #[arg(short, long)]
        force: bool,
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
fn run(command: Command) -> Result<String, String> {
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
            force,
        } => {
            files::check_new_file(&scenario, force)?;
            let files = files::read_folder(&folder)?;
            if files.is_empty() {
                return Err(format!("{}: the folder is empty", folder.display()));
            }
            let merged = scenario::merge(&files, target_encoding.map(Into::into))
                .map_err(|error| error.to_string())?;
            files::write_file(&scenario, &merged.data)?;
            show(&merged.warnings);
            let size = merged.data.len();
            Ok(format!("Wrote {} ({size} bytes)", scenario.display()))
        }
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
