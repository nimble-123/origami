//! Command-line arguments (see `docs/CLI.md`).

use clap::{ArgGroup, CommandFactory, FromArgMatches, Parser, ValueEnum};
use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DiagFormat {
    Human,
    Json,
    Sarif,
    /// Compact lines for AI agents: findings with fix hints, a NEXT step.
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CaseArg {
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum StyleArg {
    Aligned,
    Compact,
    Cleaner,
}

/// The paragraph after the options of `origami --help`: `fix` is not a clap
/// subcommand (see [`Args::from_argv`]), so it is listed here.
const PLAIN_AFTER_HELP: &str = "\
Commands:
  origami fix [OPTIONS] [PATHS]...
    Rewrite ABAP and CDS code with the rules enabled in [fix] of origami.toml,
    then format it. Opt-in and experimental: see `origami fix --help` and
    docs/REWRITES.md. Without `fix`, origami never rewrites, it only formats.";

/// The help of `origami fix`.
const FIX_ABOUT: &str = "origami fix: rewrite ABAP and CDS code with the rules enabled in [fix] of origami.toml, then format it (experimental)";
const FIX_AFTER_HELP: &str = "\
Every rule is off until its ID, or a preset that holds it, is listed in
origami.toml:

  [fix]
  rules = [\"ABAP-FIX-001\"]    # the rule IDs: origami fix --list-rules
  rules = \"all\"               # or a preset: all, cleaner-default
  rules = [\"all\", \"-ABAP-FIX-005\"]   # a preset without one rule

Without a list, `origami fix` only formats. A rewrite that fails its check is
dropped and reported as W005. The options are those of `origami`, except
--lines and --changed, which are rejected. The rules and their limits:
docs/REWRITES.md. `fix` is the command only as the first argument; to format
a directory named `fix`, write `origami ./fix`.";

/// `Default` is a command line without flags (as the MCP server uses it).
#[derive(Debug, Default, Parser)]
#[command(
    name = "origami",
    about = "Formatter for ABAP and the CDS family (DDLS, DDLX, DCL, BDEF, SRVD): layout only by default, verified rewrites on request",
    after_help = PLAIN_AFTER_HELP,
    disable_version_flag = true,
    group(ArgGroup::new("json_target").args(["version", "list_rules"]).multiple(true))
)]
pub struct Args {
    /// Files or directories. Directories are walked, honoring .gitignore and
    /// .origamiignore. Default: the current directory.
    pub paths: Vec<PathBuf>,

    /// Read one source from stdin and write the result to stdout.
    #[arg(long)]
    pub stdin: bool,

    /// Name used for language detection and config lookup; implies --stdin.
    #[arg(long, value_name = "PATH")]
    pub stdin_filepath: Option<String>,

    /// abap | ddls | ddlx | dcl | bdef | srvd | cds (CDS family, detected from content).
    #[arg(long, value_name = "LANG")]
    pub language: Option<String>,

    /// Rewrite files in place (default for paths).
    #[arg(long)]
    pub write: bool,

    /// Write nothing; exit 1 if any file would change.
    #[arg(long)]
    pub check: bool,

    /// With --check: print a unified diff of the changes to stdout.
    #[arg(long, requires = "check")]
    pub diff: bool,

    /// Show the changes origami would make, with notes on introduced line
    /// breaks; writes nothing (implies --check).
    #[arg(long, conflicts_with_all = ["diff", "write"])]
    pub review: bool,

    /// Exit 5 if any warning was emitted.
    #[arg(long)]
    pub strict: bool,

    /// Format only changes that touch these lines, START:END (1-based,
    /// inclusive; repeatable). Needs stdin mode or exactly one file.
    #[arg(long, value_name = "START:END", conflicts_with = "changed")]
    pub lines: Vec<String>,

    /// Format only lines changed against a git revision (default HEAD), plus
    /// untracked files in full. The next argument is taken as the revision
    /// unless it starts with `-`; to pass paths, write `--changed=REF path…`
    /// or put the paths first.
    #[arg(long, value_name = "REF", num_args = 0..=1, default_missing_value = "HEAD")]
    pub changed: Option<String>,

    /// Apply style rules that are still in preview.
    #[arg(long)]
    pub preview: bool,

    /// Diagnostics format; always written to stderr. Default: human, or
    /// agent when run by an AI agent (CLAUDECODE is set).
    #[arg(long, value_enum, value_name = "FORMAT", env = "ORIGAMI_DIAGNOSTICS")]
    pub diagnostics: Option<DiagFormat>,

    /// Cap the number of diagnostics per run.
    #[arg(long, default_value_t = 200, value_name = "N")]
    pub max_diagnostics: usize,

    /// Use only this config file, no discovery.
    #[arg(long, value_name = "FILE", conflicts_with = "no_config")]
    pub config: Option<PathBuf>,

    /// Ignore all config files.
    #[arg(long)]
    pub no_config: bool,

    /// Maximum line width, 40..=255 (default 120)
    #[arg(long, value_name = "N")]
    pub line_width: Option<u16>,

    /// Spaces per indent level, 1..=8 (default 2)
    #[arg(long, value_name = "N")]
    pub indent_width: Option<u8>,

    /// Case of ABAP keywords (default upper)
    #[arg(long, value_enum, value_name = "CASE")]
    pub keyword_case: Option<CaseArg>,

    /// Layout style: aligned (ABAP Cleaner layout, default), compact
    /// (the layout of origami 0.3) or cleaner (aligned with ABAP Cleaner's
    /// line breaks)
    #[arg(long, value_enum, value_name = "STYLE")]
    pub style: Option<StyleArg>,

    /// Worker threads for directory mode (default: CPU count).
    #[arg(short = 'j', long = "jobs", value_name = "N")]
    pub jobs: Option<usize>,

    /// Run as an MCP server on stdin/stdout (tools `format`, `format_files`, and the experimental `fix`, `fix_files`).
    #[arg(long)]
    pub mcp: bool,

    /// Print version and style edition.
    #[arg(long)]
    pub version: bool,

    /// With --version or --list-rules: print JSON.
    #[arg(long, requires = "json_target")]
    pub json: bool,

    /// With `origami fix`: list the rules (ID, title, language, minimum
    /// abap_release, kind, status) and the presets of `fix.rules`, then exit.
    #[arg(long)]
    pub list_rules: bool,

    /// Set by `origami fix`, never by a flag (see [`Args::from_argv`]).
    #[arg(skip)]
    pub fix: bool,
}

impl Args {
    /// Parses the command line of this process.
    pub fn try_parse_cli() -> Result<Args, clap::Error> {
        Args::from_argv(std::env::args_os())
    }

    /// Parses a command line. `fix` as the first argument is the hidden
    /// subcommand `origami fix`: the rest is read like the plain command's
    /// arguments, so the two share every option. Anywhere else, and after
    /// `--`, `fix` is a path as before; a directory named `fix` is written
    /// `./fix`.
    pub fn from_argv<I>(argv: I) -> Result<Args, clap::Error>
    where
        I: IntoIterator<Item = OsString>,
    {
        let mut argv: Vec<OsString> = argv.into_iter().collect();
        let fix = argv.get(1).is_some_and(|a| a == "fix");
        if fix {
            argv.remove(1);
        }
        let matches = Args::command_for(fix).try_get_matches_from(argv)?;
        let mut args = Args::from_arg_matches(&matches)?;
        args.fix = fix;
        Ok(args)
    }

    /// The command definition: for `origami fix` with its own help, which
    /// leaves out the two options it rejects.
    fn command_for(fix: bool) -> clap::Command {
        let cmd = Args::command();
        if !fix {
            return cmd.mut_arg("list_rules", |a| a.hide(true));
        }
        cmd.about(FIX_ABOUT)
            .override_usage("origami fix [OPTIONS] [PATHS]...")
            .after_help(FIX_AFTER_HELP)
            .mut_arg("lines", |a| a.hide(true))
            .mut_arg("changed", |a| a.hide(true))
    }

    /// The diagnostics format: as given, else agent output for AI agents,
    /// else human output.
    pub fn diag_format(&self) -> DiagFormat {
        self.diagnostics.unwrap_or_else(|| {
            if std::env::var_os("CLAUDECODE").is_some() {
                DiagFormat::Agent
            } else {
                DiagFormat::Human
            }
        })
    }

    /// Write nothing and report what would change: `--check` or `--review`.
    pub fn check_mode(&self) -> bool {
        self.check || self.review
    }

    pub fn stdin_mode(&self) -> bool {
        self.stdin || self.stdin_filepath.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::Args;
    use std::path::PathBuf;

    fn parse(argv: &[&str]) -> Args {
        Args::from_argv(argv.iter().map(Into::into)).unwrap()
    }

    #[test]
    fn fix_as_the_first_argument_is_the_subcommand() {
        let a = parse(&["origami", "fix"]);
        assert!(a.fix && a.paths.is_empty());
        let a = parse(&["origami", "fix", "--check", "--line-width", "100", "src"]);
        assert!(a.fix && a.check && a.line_width == Some(100));
        assert_eq!(a.paths, [PathBuf::from("src")]);
    }

    #[test]
    fn fix_anywhere_else_is_a_path() {
        for (argv, paths) in [
            (&["origami", "./fix"][..], &["./fix"][..]),
            (&["origami", "--check", "fix"], &["fix"]),
            (&["origami", "--", "fix"], &["fix"]),
            (&["origami", "src", "fix"], &["src", "fix"]),
            (&["origami", "fix/a.abap"], &["fix/a.abap"]),
            (&["origami", "fixes"], &["fixes"]),
        ] {
            let a = parse(argv);
            assert!(!a.fix, "{argv:?}");
            assert_eq!(a.paths, paths.iter().map(PathBuf::from).collect::<Vec<_>>());
        }
        assert!(!parse(&["origami"]).fix);
    }

    #[test]
    fn the_subcommand_takes_the_options_of_the_plain_command() {
        assert!(Args::from_argv(["origami", "fix", "--bogus"].map(Into::into)).is_err());
        assert!(parse(&["origami", "fix", "--version"]).version);
    }
}
