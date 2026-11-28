// The command line that every program on gui-2 takes: what RunInBackground
// and HumanRun.ps1 give it, and nothing else yet.

use gui_2::Theme;
use gui_2::arguments::Arguments;

fn parse(arguments: &[&str]) -> Result<Arguments, String> {
    Arguments::parse(arguments.iter().map(|argument| argument.to_string()))
}

#[test]
fn without_arguments_it_opens_on_the_primary_display_light_with_vertical_sync() {
    assert_eq!(parse(&[]).unwrap(), Arguments::default());
    let defaults = Arguments::default();
    assert_eq!((defaults.display.as_str(), defaults.vsync, defaults.theme), ("Primary", true, Theme::Light));
    assert!(!defaults.no_activate && !defaults.no_input);
}

// What RunInBackground gives every program, then --arguments' own.
#[test]
fn it_takes_what_run_in_background_gives_it() {
    let arguments = parse(&["--display", "CVVNY2", "--no-activate", "--no-input", "--vsync", "--theme", "Light", "--no-vsync", "--theme", "dark"]).unwrap();
    assert_eq!(
        arguments,
        Arguments {
            display: "CVVNY2".to_string(),
            no_activate: true,
            no_input: true,
            vsync: false,
            theme: Theme::Dark,
        }
    );
}

#[test]
fn what_it_can_t_take_says_why() {
    assert!(parse(&["--display"]).unwrap_err().contains("--display needs a value"));
    assert!(parse(&["--theme", "Blue"]).unwrap_err().contains("Light or Dark, not Blue"));
    assert!(parse(&["--script", "Keys.json"]).unwrap_err().contains("don't run scripts"));
    assert!(parse(&["--fast"]).unwrap_err().contains("--fast isn't an option"));
}
