use anstyle::Style;
use crate::theme::Purple;
use typed_builder::TypedBuilder;

/// Make a header with the options in the `HeaderConfiguration` struct
pub fn make(props: HeaderConfiguration) -> String {
    format!(
        "{:1$}{color}{label}{colon}{color:#}{maybe_newline}",
        "",
        props.indent,
        colon = if props.add_colon { ":" } else { "" },
        color = props.color,
        label = props.text,
        maybe_newline = "\n".repeat(props.newlines)
    )
}

// I hate that rust compiler will complain about camel cased properties if you don't
// provide an allow. You can't tell me what to do, you're not my dad.
#[derive(PartialEq, TypedBuilder)]
#[allow(non_snake_case, reason="You are not my dad")]
pub struct HeaderConfiguration<'a>  {
    #[allow(non_snake_case, reason="You are not my dad")]

    text: &'a str,

    #[builder(default=Purple)]
    color: Style,

    #[builder(default=0)]
    indent: usize,

    #[builder(default=0)]
    newlines: usize,

    #[builder(default=false)]
    add_colon: bool
}

