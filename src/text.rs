use anstyle::Style;

pub fn unwrap(text: &str) -> String {
    let mut spool = String::new();

    // text.lines() includes the trailing newline, so we need to remove it
    for (idx, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            // adds a linebreak after the previous line containing text, and then another
            // newline to maintain the blank line
            spool.push_str("\n\n")
        }
        else {
            // the newline can only be at the end
            spool.push_str(line.trim_end());
            spool.push_str(" ")
        }
    }

    spool
}
pub fn style_backticks(input: &str, style: Style) -> String {
    let mut parts = input.split('`').peekable();
    let mut output = String::with_capacity(input.len());
    let mut is_quoted = false;

    while let Some(part) = parts.next() {
        // Only apply styling if we are inside backticks AND there is a closing backtick ahead
        if is_quoted && parts.peek().is_some() {
            output.push_str(&format!("{style}`{part}`{style:#}"));
        } else {
            if is_quoted {
                // Re-insert the opening backtick if it was never closed
                output.push('`');
            }
            output.push_str(part);
        }
        is_quoted = !is_quoted;
    }

    output
}