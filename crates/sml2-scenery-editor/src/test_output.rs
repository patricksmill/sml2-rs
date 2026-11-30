//! Headless egui frames for tests.
//!
//! egui asserts when a frame's texture uploads are dropped without being
//! applied. Tests have no renderer, so they read the uploads they care about
//! and this wrapper discards the rest.

use eframe::egui;
use std::ops::{Deref, DerefMut};

pub(crate) struct TestOutput(pub egui::FullOutput);

impl Deref for TestOutput {
    type Target = egui::FullOutput;

    fn deref(&self) -> &egui::FullOutput {
        &self.0
    }
}

impl DerefMut for TestOutput {
    fn deref_mut(&mut self) -> &mut egui::FullOutput {
        &mut self.0
    }
}

impl Drop for TestOutput {
    fn drop(&mut self) {
        self.0.textures_delta.clear();
    }
}

pub(crate) trait RunTest {
    /// [`egui::Context::run_ui`] for a test frame.
    fn run_test(&self, raw: egui::RawInput, ui: impl FnMut(&mut egui::Ui)) -> TestOutput;
}

impl RunTest for egui::Context {
    fn run_test(&self, raw: egui::RawInput, ui: impl FnMut(&mut egui::Ui)) -> TestOutput {
        TestOutput(self.run_ui(raw, ui))
    }
}
