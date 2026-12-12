//! Uses the app like a person would: presses keys and looks at what happened to the (pretend) device.

mod common;

use std::fs;

use common::{Tester, empty_card};
use nine_lives_core::device::{Join, Phone};
use nine_lives_core::ui::Key;
use nine_lives_core::wifi::{Found, Network};

const BRIGHTNESS: usize = 1;
const WIFI: usize = 2;
const CONNECT: usize = 3;
const PAIR: usize = 5;
const TIME: usize = 6;
const SAVING: usize = 10;
const THEME: usize = 13;
const SD_CARD: usize = 17;

fn scan_result() -> Option<Vec<Found>> {
    let found = |ssid: &str, rssi, secured| Found { ssid: ssid.into(), rssi, secured };
    Some(vec![found("cafe", -70, false), found("home", -50, true)])
}

#[test]
fn only_draws_when_something_changed() {
    let mut t = Tester::new(None);
    assert!(!t.run());
    t.shell.event(nine_lives_core::ui::Event::Key(Key::Right));
    assert!(t.run());
    assert!(!t.run());
    assert_eq!(t.shell.next_tick(), 40_000, "sleeps until 22:14:00");
    t.state_mut().utc += 40;
    assert!(t.run());
    assert_eq!(t.shell.app.status.clock, "22:14");
}

#[test]
fn settings_change_and_are_saved() {
    let mut t = Tester::new(None);
    t.settings_row(BRIGHTNESS);
    t.keys(&[Key::Right; 9]);
    assert_eq!(t.settings().brightness, 10);
    assert_eq!(t.state().saved.unwrap().brightness, 10);
    t.keys(&[Key::Down; THEME - BRIGHTNESS]);
    t.key(Key::Right);
    assert_eq!((t.settings().theme().name, t.settings().led_color_label()), ("cyan", "cyan"));
    t.key(Key::Esc);
    t.key(Key::Left); // back on the home screen, where this is another page
    assert_eq!(t.settings().theme().name, "cyan");
}

#[test]
fn the_card_replaces_the_settings_in_flash() {
    let card = empty_card("config");
    let mut t = Tester::new(Some(card.clone()));
    t.settings_row(BRIGHTNESS);
    t.key(Key::Left);
    let text = fs::read_to_string(card.join("nine-lives.conf")).unwrap();
    assert!(text.contains("\nbrightness=6\n"), "{text}");
    assert!(!card.join("nine-lives.tmp").exists());

    fs::write(card.join("nine-lives.conf"), "brightness=2\n").unwrap();
    let t = Tester::new(Some(card));
    assert_eq!((t.settings().brightness, t.state().saved.unwrap().brightness), (2, 2));
}

#[test]
fn sets_the_time() {
    let mut t = Tester::new(None);
    t.settings_row(TIME);
    t.key(Key::Enter);
    t.text("2961");
    t.key(Key::Enter); // no such time: stays open
    assert_eq!(t.shell.app.clock_text(), "22:13");
    t.keys(&[Key::Left, Key::Left, Key::Left]);
    t.text("0730");
    t.key(Key::Enter);
    assert_eq!(t.shell.app.clock_text(), "07:30");
}

#[test]
fn the_phone_sets_the_clock() {
    let mut t = Tester::new(None);
    t.settings_row(7);
    t.keys(&[Key::Right; 4]); // UTC+2
    t.state_mut().phone_time = Some(1_750_000_000);
    t.run();
    assert_eq!(t.state().utc, 1_750_000_000 - 2 * 3600);
}

#[test]
fn joins_a_network_with_a_password_and_remembers_it() {
    let mut t = Tester::new(None);
    t.key(Key::Char('-'));
    assert!(t.settings().wifi && t.state().wifi, "opening it switches Wi-Fi on");
    t.state_mut().found = scan_result();
    t.run();
    t.key(Key::Enter); // the strongest comes first
    t.text("hunter2;");
    t.key(Key::Enter);
    let network = Network { ssid: "home".into(), password: "hunter2;".into() };
    assert!(t.state().join == Some((network.clone(), Join::Trying)));
    t.state_mut().join = Some((network.clone(), Join::Joined));
    t.run();
    t.run();
    assert!(t.state().networks == [network]);
    assert_eq!(t.shell.app.status.ssid.as_deref(), Some("home"));
    t.key(Key::Char('3')); // closed: the home screen has the keys again
    t.state_mut().joined = None;
    t.key(Key::Char('-'));
    t.state_mut().found = scan_result();
    t.run();
    t.key(Key::Enter);
    assert_eq!(t.state().join.as_ref().unwrap().0.password, "hunter2;", "no need to type it again");
}

#[test]
fn a_failed_join_goes_back_and_forgets_an_old_password() {
    let mut t = Tester::new(None);
    let network = Network { ssid: "home".into(), password: "old".into() };
    t.shell.app.remember_network(network.clone());
    t.settings_row(CONNECT);
    t.key(Key::Enter);
    t.state_mut().found = scan_result();
    t.run();
    t.key(Key::Enter);
    t.state_mut().join = Some((network, Join::Failed));
    t.run();
    assert!(t.state().networks.is_empty());
    t.key(Key::Char('x')); // any key: to the password, without typing it
    t.text("new");
    t.key(Key::Enter);
    assert_eq!(t.state().join.as_ref().unwrap().0.password, "new");
    t.key(Key::Esc); // stop connecting
    t.key(Key::Esc); // to the list
    t.key(Key::Esc); // close
    t.key(Key::Up); // the settings page has the keys again
    t.key(Key::Enter);
    assert!(!t.settings().wifi, "Enter on the wifi row switches it off");
}

#[test]
fn power_saving_keeps_the_radios_off() {
    let mut t = Tester::new(None);
    t.settings_row(WIFI);
    t.key(Key::Enter);
    assert!(t.state().wifi);
    t.keys(&[Key::Down; SAVING - WIFI]);
    t.key(Key::Enter);
    assert!(!t.state().wifi);
    t.key(Key::Esc);
    t.key(Key::Char('-')); // only says that power saving is on
    t.key(Key::Enter);
    t.key(Key::Char('=')); // the same for Bluetooth
    t.key(Key::Enter);
    assert!(!t.state().wifi && !t.state().bluetooth && !t.state().pairing);
    assert!(t.settings().wifi, "its own setting is untouched");
}

#[test]
fn pairs_and_forgets_a_phone() {
    let mut t = Tester::new(None);
    t.settings_row(PAIR);
    t.key(Key::Enter);
    assert!(t.state().pairing && t.state().bluetooth);
    t.state_mut().phone = Phone::Connected("A4:83:E7:12:34:56".into());
    t.run();
    t.button();
    assert_eq!(t.state().phone, Phone::None);
    t.key(Key::Esc);
    assert!(!t.state().pairing && t.state().bluetooth);
}

#[test]
fn browses_renames_and_deletes_files() {
    let card = empty_card("files");
    fs::create_dir_all(card.join("notes/old")).unwrap();
    fs::write(card.join("notes/old/a.txt"), "a").unwrap();
    fs::write(card.join("notes/todo.txt"), "milk\n").unwrap();
    fs::write(card.join("notes/taken.txt"), "keep me").unwrap();
    let mut t = Tester::new(Some(card.clone()));
    t.settings_row(SD_CARD);
    t.keys(&[Key::Enter, Key::Down, Key::Enter]); // into notes/: "<", old/, taken.txt, todo.txt

    // Rename todo.txt: a taken name is refused, a free one works and stays selected
    t.keys(&[Key::Down, Key::Down, Key::Down, Key::Char('r')]);
    t.keys(&[Key::Backspace; 8]);
    t.text("taken.txt");
    t.key(Key::Enter);
    t.key(Key::Enter); // close the error
    assert_eq!(fs::read_to_string(card.join("notes/taken.txt")).unwrap(), "keep me");
    t.key(Key::Char('r'));
    t.keys(&[Key::Backspace; 8]);
    t.text("done.txt");
    t.key(Key::Enter);
    assert_eq!(fs::read_to_string(card.join("notes/done.txt")).unwrap(), "milk\n");

    // Preview it, then delete it: the button can't say yes, Enter can
    t.keys(&[Key::Enter, Key::Esc, Key::Char('d')]);
    t.button();
    assert!(card.join("notes/done.txt").exists());
    t.key(Key::Enter);
    t.run();
    assert!(!card.join("notes/done.txt").exists());
    assert!(card.join("notes/taken.txt").exists());

    // Up, and delete the whole folder we came from
    t.keys(&[Key::Esc, Key::Char('d'), Key::Esc, Key::Char('d'), Key::Enter]);
    t.run();
    assert!(!card.join("notes").exists());
    assert!(card.join("nine-lives.conf").exists());
}

#[test]
fn a_missing_card_can_be_put_in_later() {
    let mut t = Tester::new(None);
    t.settings_row(SD_CARD);
    t.key(Key::Enter);
    t.key(Key::Char('d')); // nothing to delete
    let card = empty_card("late");
    t.state_mut().card = Some(card);
    t.key(Key::Enter);
    assert!(t.state().mounted);
    t.key(Key::Esc);
    t.key(Key::Esc);
    t.key(Key::Char('1')); // on the home screen again
}
