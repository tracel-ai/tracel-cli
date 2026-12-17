use serde::Serialize;

/// One argument of a command, as the list of the commands tells it.
#[derive(Clone, Debug, Serialize)]
pub struct Argument {
    pub name: String,
    /// The long flag, without its dashes. `None` for an argument given by its place.
    pub long: Option<String>,
    /// The short flag, without its dash.
    pub short: Option<char>,
    pub required: bool,
    /// Whether a value comes with it, rather than the flag alone.
    pub takes_value: bool,
    /// What its help calls the value, such as `NAMESPACE/NAME`, when a value comes with it.
    pub value_name: Option<String>,
    pub default: Option<String>,
    /// The values it accepts, when they are a fixed few, without those it hides.
    pub possible_values: Vec<String>,
    pub help: Option<String>,
}

impl From<&clap::Arg> for Argument {
    fn from(argument: &clap::Arg) -> Self {
        let takes_value = argument.get_action().takes_values();
        let default = argument
            .get_default_values()
            .iter()
            .map(|value| value.to_string_lossy())
            .collect::<Vec<_>>()
            .join(",");
        Self {
            name: argument.get_id().to_string(),
            long: argument.get_long().map(str::to_string),
            short: argument.get_short(),
            required: argument.is_required_set(),
            takes_value,
            value_name: takes_value.then(|| value_name(argument)),
            default: Some(default).filter(|default| takes_value && !default.is_empty()),
            possible_values: argument
                .get_possible_values()
                .iter()
                .filter(|value| takes_value && !value.is_hide_set())
                .map(|value| value.get_name().to_string())
                .collect(),
            help: argument.get_help().map(ToString::to_string),
        }
    }
}

/// What help calls the value of `argument`: the names it gives, else its own name in capitals.
fn value_name(argument: &clap::Arg) -> String {
    argument.get_value_names().map_or_else(
        || argument.get_id().as_str().to_uppercase(),
        |names| {
            names
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        },
    )
}

#[cfg(test)]
mod tests {
    use clap::builder::PossibleValue;
    use clap::{Arg, ArgAction};
    use rstest::rstest;

    use super::*;

    #[test]
    fn given_a_required_positional_when_declaring_it_then_it_has_no_flag_and_takes_a_value() {
        let argument = Argument::from(&Arg::new("model").required(true).help("Model name"));

        assert_eq!(argument.name, "model");
        assert_eq!((argument.long, argument.short), (None, None));
        assert!(argument.required && argument.takes_value);
        assert_eq!(argument.help.as_deref(), Some("Model name"));
    }

    #[test]
    fn given_a_flag_with_both_names_when_declaring_it_then_both_are_given_without_dashes() {
        let flag = Arg::new("yes")
            .long("yes")
            .short('y')
            .action(ArgAction::SetTrue);

        let argument = Argument::from(&flag);

        assert_eq!(argument.long.as_deref(), Some("yes"));
        assert_eq!(argument.short, Some('y'));
    }

    #[rstest]
    #[case::an_option_with_a_default(
        Arg::new("limit").long("limit").default_value("50"),
        true,
        Some("50"),
        &[],
    )]
    #[case::an_option_with_a_hidden_value(
        Arg::new("tempo").long("tempo").value_parser([
            PossibleValue::new("slow"),
            PossibleValue::new("fast"),
            PossibleValue::new("mute").hide(true),
        ]),
        true,
        None,
        &["slow", "fast"],
    )]
    #[case::a_flag_without_a_value(
        Arg::new("bow").long("bow").action(ArgAction::SetTrue),
        false,
        None,
        &[],
    )]
    fn given_an_argument_when_declaring_it_then_only_one_that_takes_a_value_has_values(
        #[case] argument: Arg,
        #[case] takes_value: bool,
        #[case] default: Option<&str>,
        #[case] possible_values: &[&str],
    ) {
        let argument = Argument::from(&argument);

        assert_eq!(argument.takes_value, takes_value);
        assert_eq!(argument.default.as_deref(), default);
        assert_eq!(argument.possible_values, possible_values);
    }

    #[rstest]
    #[case::a_name_it_gives(
        Arg::new("project").long("project").value_name("NAMESPACE/NAME"),
        Some("NAMESPACE/NAME")
    )]
    #[case::no_name_given(Arg::new("max_points").long("max-points"), Some("MAX_POINTS"))]
    #[case::no_value(Arg::new("bow").long("bow").action(ArgAction::SetTrue), None)]
    fn given_an_argument_when_declaring_it_then_its_value_has_the_name_its_help_gives(
        #[case] argument: Arg,
        #[case] value_name: Option<&str>,
    ) {
        let argument = Argument::from(&argument);

        assert_eq!(argument.value_name.as_deref(), value_name);
    }
}
