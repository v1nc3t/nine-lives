//! The settings as a text file on the SD card: one `name=value` line each, the value a whole number (the step shown in settings).
//!
//! The card is the master: at boot the file, if there is one, replaces the settings kept in flash, and after that every change is
//! written to it. Wi-Fi passwords and the paired phone are not in it.

use std::path::Path;
use std::{fs, io};

use crate::settings::Settings;

const FILE: &str = "nine-lives.conf";
const TEMP: &str = "nine-lives.tmp";

/// Applies the file to `settings`. False if the card has none. Lines that make no sense are skipped.
pub fn load(root: &Path, settings: &mut Settings) -> io::Result<bool> {
    let bytes = match fs::read(root.join(FILE)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    parse(&String::from_utf8_lossy(&bytes), settings);
    Ok(true)
}

/// Writes the file. It is written whole under another name first, so a pulled card never leaves half a file.
pub fn save(root: &Path, settings: &Settings) -> io::Result<()> {
    let (file, temp) = (root.join(FILE), root.join(TEMP));
    fs::write(&temp, print(settings))?;
    // The card's file system can't rename over a file
    if let Err(error) = fs::remove_file(&file)
        && error.kind() != io::ErrorKind::NotFound
    {
        return Err(error);
    }
    fs::rename(&temp, &file)
}

fn parse(text: &str, settings: &mut Settings) {
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        if let Some((name, value)) = line.split_once('=')
            && let Ok(value) = value.trim().parse()
        {
            settings.set(name.trim(), value);
        }
    }
    settings.fix();
}

fn print(settings: &Settings) -> String {
    let mut text =
        String::from("# Nine Lives settings. The app rewrites this file on every change, so comments do not survive.\n");
    for (name, value) in settings.entries() {
        text.push_str(&format!("{name}={value}\n"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_printed_parses_back() {
        let settings = Settings { theme: 3, volume: 9, wifi: true, timezone: 28, ..Settings::default() };
        let mut read = Settings::default();
        parse(&print(&settings), &mut read);
        assert_eq!(read, settings);
    }

    #[test]
    fn skips_what_it_does_not_understand() {
        let mut s = Settings::default();
        parse("# volume=1\r\n volume = 3 \r\nled=bright\nnonsense\nbogus=4\nbrightness=99\n", &mut s);
        assert_eq!(s, Settings { volume: 3, brightness: 10, ..Settings::default() });
    }
}
