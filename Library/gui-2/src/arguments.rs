// Every program's command line: the options that RunInBackground gives every
// program, and HumanRun.ps1's --display. Programs on gui-2 have no
// Settings.json yet, so these are all there is, and each has its default.

use crate::theme::Theme;

pub const USAGE: &str = "[--display <identifier>|Primary] [--no-activate] [--no-input] [--vsync|--no-vsync] [--theme Light|Dark]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arguments {
    // The display to open on, as IdentifyDisplays prints it, or Primary.
    pub display: String,
    // Opens beneath the other windows, without taking focus.
    pub no_activate: bool,
    // Doesn't start GameInput, so the program reads no input at all.
    pub no_input: bool,
    pub vsync: bool,
    pub theme: Theme,
}

impl Default for Arguments {
    fn default() -> Self {
        Arguments {
            display: "Primary".to_string(),
            no_activate: false,
            no_input: false,
            vsync: true,
            theme: Theme::Light,
        }
    }
}

impl Arguments {
    // Of an option given twice, the last one says.
    pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Arguments, String> {
        let mut parsed = Arguments::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let mut value = || arguments.next().ok_or_else(|| format!("{argument} needs a value after it."));
            match argument.as_str() {
                "--display" => parsed.display = value()?,
                "--no-activate" => parsed.no_activate = true,
                "--no-input" => parsed.no_input = true,
                "--vsync" => parsed.vsync = true,
                "--no-vsync" => parsed.vsync = false,
                "--theme" => {
                    let theme = value()?;
                    parsed.theme = Theme::parse(&theme).ok_or_else(|| format!("--theme must be Light or Dark, not {theme}."))?;
                }
                "--script" | "--output" => return Err("Programs on gui-2 don't run scripts yet: test their input with their tests.".to_string()),
                _ => return Err(format!("{argument} isn't an option.")),
            }
        }
        Ok(parsed)
    }
}
