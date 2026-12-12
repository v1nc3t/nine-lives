//! Everything in nine lives that is not hardware: the UI framework ([`ui`]), the screens ([`screens`]) and the
//! logic behind them. It runs on the PC too, so it can be tested without a Cardputer. The hardware is reached
//! through the [`device::Device`] trait, which the firmware implements.

pub mod app;
pub mod boot;
pub mod clock;
pub mod config;
pub mod device;
pub mod screens;
pub mod settings;
pub mod shell;
pub mod sound;
#[path = "../../src/modules/theme.rs"]
pub mod theme;
pub mod ui;
pub mod wifi;
