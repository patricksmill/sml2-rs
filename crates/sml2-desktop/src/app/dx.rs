use super::DesktopApp;
use super::file_picker::{FilePicker, InputKind, PickerResult};
use super::theme;
use crate::dx_import::{self, Event, Worker};
use eframe::egui::{Context, Ui};

/// Settings owns the persisted choice; a door action can update it during this tick.
pub(super) fn prepare_tick(
    session: &mut sml2_runtime::Session,
    settings: &crate::settings::Settings,
    installed: bool,
) {
    session.character = settings.character;
    if let sml2_runtime::session::SessionState::FileSelect(file_select) = &mut session.state {
        file_select.set_character_door_enabled(settings.dx_mode && installed);
    }
}

impl DesktopApp {
    /// Startup: `--dx` (from RecompLauncher) installs or keeps DX graphics; a
    /// bad file starts the game without DX and says why in Settings.
    pub(super) fn launch_dx(&mut self) {
        let Some(path) = self.options.dx.clone() else {
            return self.restore_dx();
        };
        let assets = self.options.assets.clone();
        let installed = self.settings.dx_installation.clone();
        self.dx_enable_on_install = installed.is_none();
        self.dx_message = "Checking DX graphics…".into();
        self.dx_restore = true;
        self.dx_worker = Some(Worker::start(move |cancel, progress| {
            dx_import::presentation(dx_import::launch(
                &dx_import::cache_root()?,
                &assets,
                installed,
                &path,
                cancel,
                progress,
            ))
        }));
    }

    pub(super) fn restore_dx(&mut self) {
        let Some(key) = self.settings.dx_installation.clone() else {
            return;
        };
        let assets = self.options.assets.clone();
        self.dx_message = "Checking installed DX graphics…".into();
        self.dx_restore = true;
        self.dx_worker = Some(Worker::start(move |cancel, _| {
            dx_import::presentation(dx_import::restore(
                &dx_import::cache_root()?,
                &assets,
                key,
                cancel,
            ))
        }));
    }

    pub(super) fn poll_dx(&mut self) {
        let events: Vec<_> = self
            .dx_worker
            .as_ref()
            .map(|worker| worker.events.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                Event::FileChosen(path) => {
                    self.dx_restore = false;
                    self.input.suppress_until_release();
                    self.menu = Default::default();
                    let cancelled = self
                        .dx_worker
                        .as_ref()
                        .is_some_and(|w| w.cancelled.load(std::sync::atomic::Ordering::Acquire));
                    self.dx_worker = None;
                    if cancelled {
                        let pick = self.library_pick.take();
                        self.dx_message = match pick {
                            Some(super::LibraryPick::Rom) => "ROM import cancelled.".into(),
                            _ => "DX import cancelled; previous installation retained".into(),
                        };
                    } else if let Some(path) = path {
                        if self.library_pick.is_some() {
                            self.accept_library_file(path);
                        } else {
                            self.import_dx_path(path);
                        }
                    } else {
                        self.dx_message =
                            "No file selected in the system dialog. Choose a file in the browser or cancel."
                                .into();
                        let start =
                            std::env::current_dir().unwrap_or_else(|_| self.options.assets.clone());
                        self.dx_picker = Some(match self.library_pick {
                            Some(super::LibraryPick::Rom) => {
                                FilePicker::for_kind(start, InputKind::Original)
                            }
                            _ => FilePicker::new(start),
                        });
                    }
                }
                Event::Progress(text) => self.dx_message = text.into(),
                Event::Finished(result) => {
                    let cancelled = self
                        .dx_worker
                        .as_ref()
                        .is_some_and(|w| w.cancelled.load(std::sync::atomic::Ordering::Acquire));
                    let restore = self.dx_restore;
                    let enable = std::mem::take(&mut self.dx_enable_on_install);
                    self.dx_restore = false;
                    self.dx_worker = None;
                    if cancelled {
                        self.dx_message =
                            "DX import cancelled; previous installation retained".into();
                    } else {
                        match result {
                            Ok((key, bundle)) => {
                                self.settings.dx_installation = Some(key);
                                self.dx_bundle = Some((bundle).into());
                                self.library.dx_installed = true;
                                self.library.dx_error.clear();
                                if enable {
                                    self.settings.dx_mode = true;
                                    self.library.dx_mode = true;
                                }
                                self.dx_message = format!("Installed {}", sml2_dx::REVISION);
                            }
                            Err(error) if restore => self.fail_dx_restore(error),
                            Err(error) => self.dx_message = error,
                        }
                    }
                }
            }
        }
    }

    /// Missing files or a fingerprint mismatch turn DX mode off. The install stays.
    fn fail_dx_restore(&mut self, error: String) {
        self.settings.dx_mode = false;
        self.library.dx_mode = false;
        self.library.dx_error = error.clone();
        self.dx_message = error;
        match self.settings.save(&self.options.paths.settings) {
            Ok(()) => {
                self.saved_settings = self.settings.clone();
                self.allow_save = true;
            }
            Err(error) => {
                self.status = Some(format!("Settings could not be saved: {error}"));
            }
        }
    }

    pub(super) fn import_dx_path(&mut self, path: std::path::PathBuf) {
        let assets = self.options.assets.clone();
        self.dx_picker = None;
        self.dx_restore = false;
        self.dx_enable_on_install = false;
        // Enter/Space used by the picker must not activate a Home menu item.
        self.input.suppress_until_release();
        self.menu = Default::default();
        self.dx_worker = Some(Worker::start(move |cancel, progress| {
            dx_import::presentation(dx_import::import_path(
                &dx_import::cache_root()?,
                &assets,
                &path,
                cancel,
                progress,
            ))
        }));
    }

    /// Settings → Mods keeps the character. Settings → Game owns installation.
    pub(super) fn dx_controls(&mut self, ui: &mut Ui) {
        theme::section(ui, "SML2DX");
        let character = self.settings.character;
        if self.menu.choice(ui, "Character", character.label().into()) != 0 {
            self.settings.character = character.next();
        }
        self.menu
            .describe("Chooses whether you play as Mario or Luigi.");
    }

    /// One chooser at a time. A second request is ignored while an import is running.
    pub(super) fn start_library_import(&mut self, kind: super::LibraryPick) {
        if self.library.importing || self.dx_worker.is_some() || self.library_pick.is_some() {
            return;
        }
        let row = match kind {
            super::LibraryPick::Rom => crate::library::Row::Rom,
            super::LibraryPick::Dx => crate::library::Row::Dx,
        };
        let enabled = match kind {
            super::LibraryPick::Dx => self.can_import_dx(),
            super::LibraryPick::Rom => self.library.row_enabled(row) && !self.library.checking,
        };
        if !enabled {
            return;
        }
        let input_kind = match kind {
            super::LibraryPick::Rom => InputKind::Original,
            super::LibraryPick::Dx => InputKind::Dx,
        };
        self.library_pick = Some(kind);
        self.dx_restore = false;
        self.dx_worker = Some(Worker::choose_file(move || {
            // Unit tests drive this path; they must never open a native dialog.
            if cfg!(test) {
                return None;
            }
            rfd::FileDialog::new()
                .set_title(input_kind.title())
                .add_filter("Supported files", input_kind.extensions())
                .pick_file()
        }));
    }

    /// The in-app ROM browser, drawn over whichever screen is showing.
    pub(super) fn dx_picker_window(&mut self, ctx: &Context) {
        let choice = self.dx_picker.as_mut().and_then(|picker| picker.show(ctx));
        match choice {
            Some(PickerResult::Selected(path)) => {
                if self.library_pick.is_some() {
                    self.accept_library_file(path);
                } else {
                    self.import_dx_path(path);
                }
            }
            Some(PickerResult::Cancelled) => {
                self.dx_picker = None;
                self.input.suppress_until_release();
                self.menu = Default::default();
                let pick = self.library_pick.take();
                self.dx_message = match pick {
                    Some(super::LibraryPick::Rom) => "ROM import cancelled.".into(),
                    _ => "DX import cancelled; previous installation retained".into(),
                };
            }
            None => {}
        }
    }
}
