//! Desktop policies outside the parity simulation: settings, input and timing.

pub mod dx_import;
pub mod input;
pub mod library;
pub mod settings;
pub mod timing;
pub mod update;
pub mod vanilla_import;

#[cfg(feature = "native")]
pub mod achievements;
#[cfg(feature = "native")]
pub mod app;
#[cfg(any(feature = "native", test))]
pub mod controllers;
#[cfg(feature = "native")]
pub mod game;
#[cfg(feature = "native")]
mod menu;
#[cfg(all(feature = "native", test))]
mod test_output;

#[cfg(feature = "native")]
pub mod ui;
