#![allow(non_upper_case_globals)]
#![allow(unused_variables)]

mod contrast;
mod theme;
mod configurable_header;
mod text;

pub use theme::{Element, Theme, ThemeDefinition};

use anstyle::{RgbColor, Style};
use clap::builder::StyledStr;
use clap::{Arg, ArgAction, Command};
use console::{AnsiCodeIterator, measure_text_width};
use contrast::box_background;
use std::sync::Arc;
use terminal_size::{Width, Height, terminal_size};
use textwrap::wrap_algorithms::Penalties;
use textwrap::{Options, WrapAlgorithm};
use theme::{Cobalt, ThemeKey, theme};
use crate::configurable_header::HeaderConfiguration;
use crate::text::style_backticks;

const INDENT  : &str = "  ";
const SPACE   : &str = " ";
const DIVIDER : &str = " ";

/// Fewest columns help text is wrapped to, however narrow the terminal is
const MIN_HELP_WIDTH: usize = 20;

/// Fewest columns a background box spans, however short the text inside it is
const MIN_BOX_WIDTH: usize = 64;

/// Build custom help output from the command object
/// the `theme_key` and `def` arguments will be used in a bit when we handle
/// user-defined themes
pub fn help_from_command(cmd: &mut Command, theme_key: Option<ThemeKey>, def: Option<ThemeDefinition>) -> Option<String> {
    let used_key = theme::init();

    let rendered = cmd.render_usage().to_string();

    // reading .min() at the end can be misleading; it means "no more than 125 cols"
    let max_usable_width: usize = terminal_size()
        .map_or(80, |(Width(w), Height(_))| w as usize)
        .min(125);

    // ## SELF NOTE
    // A thread-safe reference-counting pointer. `Arc` is an acronym for
    // 'Atomically Reference Counted', and the value is garbage collected
    // when the reference count becomes zero
    let help_theme: Arc<Theme> = theme(used_key);

    let usage_block = usage_string(rendered, &*help_theme);
    let args_block  = positional_args_definitions(cmd.get_positionals().collect(), &*help_theme, &max_usable_width);

    // there is no method like .get_flags() -- requires getting the pool of all arguments
    // and iterating over them and finding flags (identifying flags)
    let mut flags: Vec<&Arg> = cmd
        .get_arguments()
        .filter(|arg| {
            matches!(arg.get_action(), ArgAction::SetTrue | ArgAction::SetFalse | ArgAction::Count)
        })
        .collect();

    let mut options: Vec<&Arg> = cmd
        .get_opts()
        .collect();

    options.append(&mut flags);

    // if there is no "long about" value, the returned value is None
    let summary = summary(
        cmd.get_long_about().unwrap_or_default().to_string().trim(),
        &*help_theme,
        &max_usable_width
    );

    let opts_block = opts_string(options, &*help_theme, &max_usable_width);

    // this is more than annoying … clap-rs will strip any leading or trailing space
    // from help text even if you explicitly add it with .before_help or .after_help …
    // and that's why I'm playing silly shenanigans with zero-width spaces so it won't
    // strip off any leading or trailing newlines or spaces
    let formatted = if summary.is_some() {
        format!(
            "{zero_width_space}\n{summary_txt}\n\n{usage}\n\n{args}\n{opts}\n{zero_width_space}",
            usage            = usage_block,
            opts             = opts_block,
            args             = args_block,
            zero_width_space = '\u{200B}',
            summary_txt      = summary.unwrap(),
        )
    } else {
        format!("\n{usage_block}\n\n{args_block}\n{opts_block}")
    };


    Some(formatted)
}

fn summary(long_about: &str, theme: &Theme, max_line: &usize) -> Option<String> {
    if long_about.to_string().is_empty() {
        None
    }
    else {
        let max_len = max_line - 10;

        // includes a newline at the end
        let header_config = HeaderConfiguration::builder()
            .text("SUMMARY")
            .indent(1)
            .color(theme.get(Element::SummaryHeader))
            .newlines(2)
            .build();

        // inserts a blank line between header and summary text
        let mut spool = configurable_header::make(header_config);

        // boxed lines have a 1 space "indent" by default, more indentation is additive
        let wrapped = format_summary(
            &*long_about.to_string(),
            &max_len,
            1
        );

        spool.push_str(
            format!(
                "{color}{text}{color:#}",
                color = theme.get(Element::SummaryText),
                text  = wrapped.as_str()
            ).as_str()
        );

        Some(boxed(spool.as_str()))
    }
}
fn format_summary(summary_txt: &str, max_line: &usize, indent: usize) -> String {
    let indent_src = " ".repeat(indent);
    let indent_str = indent_src.as_str();

    let options = Options::new(*max_line)
        .wrap_algorithm(WrapAlgorithm::OptimalFit(Penalties::new()))
        .initial_indent(indent_str)
        .subsequent_indent(indent_str);

    let styled = style_backticks(summary_txt, Cobalt);
    // should upgrade this to the Reflow library but I haven't tested it as a imported
    // crate vs the CLI tool
    textwrap::fill(text::unwrap(styled.as_ref()).as_str(), options)
}


/// Returns the initial "usage" header and its contents, terminal coloring
/// applied to the text and read to write to STD OUT
///
/// @param { String } rendered
/// The rendered version of "usage" from clap, without color codes
///
/// @param { &Theme } theme
/// The caller has Arc<Theme> but dereferences it and provides `&Theme`
/// when calling this function
///
/// @param { &usize } terminal_width
/// number of columns available at the time the command was called
///
/// @return { String }
fn usage_string(rendered: String, theme: &Theme) -> String {
    let mut result: Vec<String> = Vec::new();

    let header_config = HeaderConfiguration::builder()
        .text("USAGE")
        .indent(2)
        .color(theme.get(Element::Headers))
        .newlines(2)
        .add_colon(false)
        .build();

    let header = configurable_header::make(header_config);
    result.push(header);

    let usage: Vec<&str> = rendered.split(" ").collect::<Vec<&str>>();
    let binary_name_position: usize = 1;

    let mut last = PreviousElement::None;
    let mut cmd_parts: Vec<String> = Vec::new();

    for (index, element) in usage.iter().enumerate() {
        let color: Style = match element {
            part if part.starts_with("Usa") => {
                last = PreviousElement::UsageLabel;
                theme.get(Element::Headers)
            }
            part if part.starts_with("--") => {
                last = PreviousElement::LongOpt;
                theme.get(Element::Options)
            },
            part if part.starts_with("<") && matches!(last, PreviousElement::LongOpt) => {
                last = PreviousElement::OptValue;
                theme.get(Element::ArgNames)
            },
            part if part.starts_with("<") => {
                last = PreviousElement::Positional;
                theme.get(Element::Positional)
            },
            part if part.starts_with("[OPT") => {
                last = PreviousElement::OptionsLabel;
                theme.get(Element::ArgNames)
            }
            part if index == binary_name_position => {
                theme.get(Element::Executable)
            },
            _ => {
                theme.get(Element::Default)
            }
        };

        // the name of the executable (binary) - only one space to indent two because join()
        if index == binary_name_position {
            cmd_parts.push(format!("{SPACE}{color}{}{color:#}", element.to_lowercase().trim()))
        }
        else if ! element.starts_with("Usage") {
            cmd_parts.push(format!("{color}{}{color:#}", element));
        }
    }

    result.push(boxed(&cmd_parts.join(SPACE)));

    result.join("")
}

/// Draws a background "box" around one or more lines of text, shaded relative to the
/// terminal background, with an empty row above and below the text
///
/// @param { &str } text
/// The text to box, which may already contain color codes; colors can span lines. The box
/// is as wide as the longest line. Lines are not wrapped, so wrap long text before boxing it
///
/// @return { String }
/// The indented lines of the box, without a trailing newline
fn boxed(text: &str) -> String {
    let RgbColor(r, g, b) = box_background();
    let bb    = &format!("\x1b[48;2;{r};{g};{b}m");
    let reset = &format!("\x1b[0m{bb}");

    let longest_line = text.lines().map(measure_text_width).max().unwrap_or(0);
    let box_width    = (longest_line + 1 + 4).max(MIN_BOX_WIDTH);
    let border       = format!("{INDENT}{bb}{}\x1b[0m", SPACE.repeat(box_width));

    let mut rows = vec![border.clone()];

    // every row ends with a reset, so styles still open at the end of a line have to be
    // re-opened at the start of the next one
    let mut open_styles = String::new();

    for line in text.lines() {
        let line = format!("{open_styles}{line}");
        open_styles = unclosed_styles(&line);

        // Each {color:#} emits \x1b[0m (full reset, clears bg), and {color} may emit \x1b[49m
        // (bg-to-default). Post-process both so the box bg is maintained throughout the line.
        let processed = line
            .replace("\x1b[49m", bb)
            .replace("\x1b[0m", reset);

        // keeps open styles (underline, background) from bleeding into the padding
        let close     = if open_styles.is_empty() { "" } else { reset.as_str() };
        let right_pad = SPACE.repeat(box_width - measure_text_width(&line) - 1);

        rows.push(format!("{INDENT}{bb} {bb}{processed}{close}{right_pad}\x1b[0m"));
    }

    rows.push(border);
    rows.join("\n")
}

/// Returns the style codes in `line` that have not been cleared by a reset
fn unclosed_styles(line: &str) -> String {
    let mut open = String::new();

    for (part, is_code) in AnsiCodeIterator::new(line) {
        if is_code && part == "\x1b[0m" {
            open.clear();
        }
        else if is_code && part.ends_with('m') {
            open.push_str(part);
        }
    }

    open
}

/// param { Vec<&Arg> } positionals
/// positional arguments array (vector)
/// 
/// @param { &Theme } theme
/// The caller has Arc<Theme> but dereferences it and provides `&Theme`
/// when calling this function
///
/// @param { &usize } terminal_width
/// number of columns available at the time the command was called
///
/// @return { String }
fn positional_args_definitions(positionals: Vec<&Arg>, theme: &Theme, terminal_width: &usize) -> String {
    let rgb_var = theme.get(Element::PositionalArgDescription);

    let header_config = HeaderConfiguration::builder()
        .text("POSITIONAL ARGUMENTS")
        .indent(2)
        .color(theme.get(Element::Headers))
        .newlines(2)
        .add_colon(false)
    .build();

    let mut spool = configurable_header::make(header_config);
    let default_help_text  = StyledStr::from("no additional information");

    // pairs each "<NAME>" with its argument, so the longest name is known before
    // any of the help text is formatted
    let named: Vec<(String, &Arg)> = positionals
        .into_iter()
        .filter_map(|arg| {
            let name = arg.get_value_names()?.first()?;
            Some((format!("<{name}>"), arg))
        })
        .collect();

    // every name is padded to the length of the longest, plus an additional three
    // to account for the "connector" (i.e., "<name> - ")
    let max_label_space = named
        .iter()
        .map(|(name, _)| measure_text_width(name))
        .max()
        .unwrap_or(0) + 3 + INDENT.len();

    // wrapped lines start in the same column as the first line of help text but this
    // value is used for follow on lines for the same item
    let help_indent = SPACE.repeat(max_label_space);

    for (name, positional) in named {
        let help_text = positional.get_help().unwrap_or(&default_help_text).to_string()
            .replace("\n", " ");

        // textwrap counts the indent as part of the line width, so the full terminal
        // width is the correct limit here
        let options = Options::new(*terminal_width)
            .wrap_algorithm(WrapAlgorithm::OptimalFit(Penalties::new()))
            .initial_indent(&help_indent)
            .subsequent_indent(&help_indent);

        let wrapped  = textwrap::fill(&help_text, options);
        // the first line follows the name, so it doesn't need the indent
        let fmt_help = wrapped.strip_prefix(&help_indent).unwrap_or(&wrapped);

        let label_space = measure_text_width(&name) + INDENT.len() + 3;
        let padding  = SPACE.repeat(max_label_space - label_space);

        spool.push_str(
            format!(
                "{INDENT}{rgb_var}{name}{rgb_var:#} - {padding}{fmt_help}\n"
            ).as_ref()
        );
    }

    spool
}

fn opts_string(opts: Vec<&Arg>, theme: &Theme, terminal_width: &usize) -> String {
    let rgb_option = theme.get(Element::Options);
    let rgb_var    = theme.get(Element::ArgNames);

    let baseline_indent_len = 2;
    let baseline_indent     = SPACE.repeat(baseline_indent_len);

    let generated_header = make_header("FLAGS AND OPTIONS", theme);
    let header = generated_header.trim_end();

    let default_help_text  = StyledStr::from("no additional information\n");

    let mut spool = String::from(header);

    // the built-in help and version flags are always printed, so the label column is never
    // narrower than "-V, --version" (the longer of the two)
    let mut longest_opt_label: usize = "-V, --version".len() + baseline_indent_len;
    let mut opt_strings: Vec<String> = Vec::new();

    // puts strings for the options/flags (like "-f, --files") into an array while
    // tracking the longest one that's been seen
    for option in opts.clone() {
        let long_opt  = option.get_long();
        let short_opt = option.get_short();

        let opts_str = {
            if long_opt.is_some() && short_opt.is_some() {
                format!(
                    "{rgb_option}-{}{rgb_option:#}, {rgb_option}--{}{rgb_option:#}",
                    short_opt.unwrap(),
                    long_opt.unwrap()
                )
            } else if long_opt.is_some() {
                format!("{rgb_option}--{}{rgb_option:#}", long_opt.unwrap())
            } else {
                format!("{rgb_option}-{}{rgb_option:#}", short_opt.unwrap())
            }
        };

        let mut value_names_str = String::new();

        // only find the values for non-flag arguments, its understood if an option is
        // documented as "-f, --files-only" it's a flag, and set to true when included
        if ! matches!(option.get_action(), ArgAction::SetTrue | ArgAction::SetFalse | ArgAction::Count) {
            let value_names = option.get_value_names();

            if value_names.is_some() {
                value_names_str.push_str(
                    value_names.unwrap()
                        .iter()
                        .map(|vn| { format!("{rgb_var}<{}>{rgb_var:#}", vn) })
                        .collect::<Vec<String>>()
                        .join(SPACE)
                        .as_str()
                )
            }
        }

        // combines, with a space, the opt name and value indicator, like "--null-value <null_value>"
        let opts_string = format!("{opts_str} {value_names_str}");

        // gives the total columns used by the longest label starting at the first column
        longest_opt_label = longest_opt_label.max(
            measure_text_width(&opts_string.trim()) + baseline_indent_len
        );

        opt_strings.push(opts_string.trim().to_string());
    }

    let mut idx: usize = 0;

    let space_between_flag_and_help_text = 2;

    // `longest_opt_label` is the longest label (i.e., "-f, --flag <country") and adding
    // `space_between_flag_and_help_text` to it gives the start column for help text
    let opt_label_space       = longest_opt_label + space_between_flag_and_help_text;
    let follow_on_line_indent = SPACE.repeat(opt_label_space);
    let initial_line_space    = SPACE.repeat(space_between_flag_and_help_text);

    // on terminals too narrow to fit the labels and help text side by side, lines run past the
    // edge and are wrapped by the terminal itself
    let max_line_length = terminal_width.saturating_sub(opt_label_space).max(MIN_HELP_WIDTH);

    let optimal = WrapAlgorithm::OptimalFit(Penalties::new());
    let options = Options::new(max_line_length).wrap_algorithm(optimal);

    // opt_strings have NO INDENTATION applied at this point
    for options_string in opt_strings {
        let option = opts.get(idx).unwrap();

        let resolved_txt: String = option.get_long_help()
            .or_else(|| option.get_help())
            .map(|s| s.ansi().to_string())
            .unwrap_or_else(|| "No description available".to_string());

        if resolved_txt.is_empty() {
            spool.push_str(
                format!("{baseline_indent}{options_string}\n\n").as_ref()
            )
        }
        else {
            // if the help text is multi-line, it needs to be flattened before wrapping when the
            // caller has defined the help text as "use verbatim"
            let flattened = text::unwrap(resolved_txt.as_ref());

            // description text has no coloring applied by the theme so we can mess around with it
            // here without fear (at the moment)
            let highlighted = style_backticks(&flattened, Cobalt);

            let wrapped: String  = textwrap::fill(&highlighted, &options);
            let lines: Vec<&str> = wrapped.split('\n').collect();

            for (index, line) in lines.iter().enumerate() {
                if index == 0 {
                    // gets the first line of help text to the same column on every flag
                    let pad_len = longest_opt_label - measure_text_width(&options_string) - baseline_indent_len + space_between_flag_and_help_text;
                    let padding = SPACE.repeat(pad_len);

                    spool.push_str(
                        format!("\n{baseline_indent}{options_string}{padding}{line}\n").as_ref()
                    );
                }
                else {
                    spool.push_str(
                        format!("{follow_on_line_indent}{line}\n").as_ref()
                    )
                }
            }
        }

        idx = idx + 1;
    }

    let help_str     = format!("{rgb_option}-h{rgb_option:#}, {rgb_option}--help{rgb_option:#}");
    let help_len     = measure_text_width(&help_str);
    let help_pad_len = longest_opt_label - help_len - baseline_indent_len + space_between_flag_and_help_text;
    let help_padding = SPACE.repeat(help_pad_len);

    spool.push_str(
        format!("\n{baseline_indent}{rgb_option}-h{rgb_option:#}, {rgb_option}--help{rgb_option:#}{help_padding}Prints this help text to the screen.\n").as_ref()
    );

    let version_str = format!("{rgb_option}-V{rgb_option:#}, {rgb_option}--version{rgb_option:#}");
    let version_len = measure_text_width(&version_str);
    let version_pad_len = longest_opt_label - version_len - baseline_indent_len + space_between_flag_and_help_text;
    let version_padding = SPACE.repeat(version_pad_len);

    spool.push_str(
        format!("\n{baseline_indent}{rgb_option}-V{rgb_option:#}, {rgb_option}--version{rgb_option:#}{version_padding}Print version information.\n\n").as_ref()
    );

    spool
}


/// A thread-safe reference-counting pointer. 'Arc' stands for 'Atomically
/// Reference Counted'. Includes a blank line AFTER the header by default
fn make_header(label: &str, theme: &Theme) -> String {
    let divider_rgb = theme.get(Element::Divider);
    let header_rgb  = theme.get(Element::Headers);

    let header = format!("{INDENT}{header_rgb}{label}{header_rgb:#}\n{INDENT}{divider_rgb}{DIVIDER}{divider_rgb:#}\n");
    header
}

#[repr(u8)]
enum PreviousElement {
    None         = 1,
    LongOpt      = 3,
    OptValue     = 4,
    Positional   = 5,
    OptionsLabel = 6,
    UsageLabel   = 7
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_render_when_terminal_is_narrower_than_labels() {
        let help_theme = theme(theme::init());
        let arg = Arg::new("out").long("output-path").value_name("path").help("Where the output goes");

        for width in [1, 10, 27, 28] {
            let rendered = opts_string(vec![&arg], &help_theme, &width);
            assert!(rendered.contains("Where the output"), "width {width}: {rendered}");
        }
    }

    #[test]
    fn boxed_rows_share_the_width_of_the_longest_line() {
        let long = "x".repeat(MIN_BOX_WIDTH + 10);

        for text in ["one line".to_string(), format!("short\n\n{long}\nend")] {
            let result = boxed(&text);
            let widths: Vec<usize> = result.lines().map(measure_text_width).collect();

            assert_eq!(widths.len(), text.lines().count() + 2);
            assert!(widths.iter().all(|w| *w == widths[0]), "{widths:?}");
        }
    }

    #[test]
    fn boxed_carries_open_styles_to_the_next_line_only_until_reset() {
        let red    = "\x1b[31m";
        let result = boxed(&format!("{red}first\nsecond\x1b[0m\nthird"));
        let rows: Vec<&str> = result.lines().collect();

        assert!(rows[1].contains(&format!("{red}first")));
        assert!(rows[2].contains(&format!("{red}second")));
        assert!(!rows[3].contains(red));
    }
}
