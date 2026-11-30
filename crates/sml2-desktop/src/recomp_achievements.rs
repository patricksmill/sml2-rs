//! [Recomp Achievements](https://github.com/elripalda/RecompAchievements)
//! reporting over RecompLauncher's local channel.
//!
//! This is a native Rust client for the SDK's channel, format version 1
//! (`docs/SPEC.md` in that repository). RecompLauncher starts the game with
//! `RL_SESSION` naming a Unix socket (Linux, macOS) or a named pipe (Windows).
//! Both sides send one JSON object per line. The game is an *events* source:
//! it reports each met condition by name, and the launcher's hosted list maps
//! names to achievements. The launcher shows the toast, keeps the unlocks and
//! does the Ranked checks; the game stores nothing and never talks to a server.
//!
//! Without `RL_SESSION`, or when the launcher goes away, every call returns at
//! once and the game plays on.

use serde_json::{Value, json};
use sml2_core::achievements::Achievement;
use sml2_runtime::session::AchievementReport;
use std::ffi::OsStr;

/// The SDK channel format this client speaks.
pub const SDK_VERSION: u32 = 1;
/// The variable RecompLauncher sets to the channel's name.
pub const SESSION_VAR: &str = "RL_SESSION";
/// The console named in `hello`. Events lists carry no memory rules.
const CONSOLE: &str = "gb";

/// One game's connection to RecompLauncher's achievement channel.
pub struct RecompAchievements {
    channel: Option<channel::Channel>,
    /// The game tick stamped on `event` and `save_loaded`.
    frame: u64,
    /// Casual reasons already sent; one message per reason is enough.
    casual: Vec<&'static str>,
}

impl RecompAchievements {
    /// Not connected: every call is a no-op.
    pub fn disconnected() -> Self {
        Self {
            channel: None,
            frame: 0,
            casual: Vec::new(),
        }
    }

    /// Connect when RecompLauncher set `RL_SESSION`; otherwise disconnected.
    pub fn from_env() -> Self {
        match std::env::var_os(SESSION_VAR) {
            Some(session) if !session.is_empty() => Self::connect(&session),
            _ => Self::disconnected(),
        }
    }

    /// Open the named channel and send `hello`. A channel that cannot be
    /// opened leaves this disconnected.
    pub fn connect(session: &OsStr) -> Self {
        let mut this = Self::disconnected();
        this.channel = channel::Channel::open(session).ok();
        this.send(json!({
            "t": "hello",
            "sdk": SDK_VERSION,
            "console": CONSOLE,
            "memory": false,
            "version": env!("CARGO_PKG_VERSION"),
        }));
        this
    }

    pub fn is_connected(&self) -> bool {
        self.channel.is_some()
    }

    /// Advance to game tick `frame` and drain what the launcher sent. An
    /// events client needs none of it: `list` carries memory rules, `quiet`
    /// hides a toast the game does not draw, and `peek` needs memory reads,
    /// which `hello` declined.
    pub fn frame(&mut self, frame: u64) {
        self.frame = frame;
        let closed = self
            .channel
            .as_mut()
            .is_some_and(|channel| channel.drain().is_err());
        if closed {
            self.channel = None;
        }
    }

    pub fn report(&mut self, report: AchievementReport) {
        match report {
            AchievementReport::Unlocked(achievement) => self.event(achievement),
            AchievementReport::SaveLoaded => {
                self.send(json!({ "t": "save_loaded", "frame": self.frame }));
            }
        }
    }

    /// Report a met condition. Repeats are harmless: an achievement unlocks
    /// once.
    pub fn event(&mut self, achievement: Achievement) {
        self.send(json!({
            "t": "event",
            "name": achievement.event(),
            "frame": self.frame,
        }));
    }

    /// Unlocks from now on count as Casual, not Ranked (debug tools, frame
    /// stepping). Sent once per reason.
    pub fn casual(&mut self, reason: &'static str) {
        if self.channel.is_none() || self.casual.contains(&reason) {
            return;
        }
        self.casual.push(reason);
        self.send(json!({ "t": "casual", "reason": reason }));
    }

    /// Send one line. A broken channel is closed quietly: the game keeps
    /// running and achievements stop reporting.
    fn send(&mut self, message: Value) {
        let Some(channel) = &mut self.channel else {
            return;
        };
        let mut line = message.to_string();
        line.push('\n');
        if channel.send(line.as_bytes()).is_err() {
            self.channel = None;
        }
    }
}

#[cfg(unix)]
mod channel {
    use std::ffi::OsStr;
    use std::io::{self, ErrorKind, Read, Write};
    use std::os::unix::net::UnixStream;

    /// A launcher that stops reading for this long is treated as gone.
    const SEND_RETRIES: u32 = 10_000;

    pub struct Channel(UnixStream);

    impl Channel {
        pub fn open(name: &OsStr) -> io::Result<Self> {
            let stream = UnixStream::connect(name)?;
            stream.set_nonblocking(true)?;
            Ok(Self(stream))
        }

        pub fn send(&mut self, mut bytes: &[u8]) -> io::Result<()> {
            let mut retries = 0;
            while !bytes.is_empty() {
                match self.0.write(bytes) {
                    Ok(0) => return Err(ErrorKind::WriteZero.into()),
                    Ok(written) => bytes = &bytes[written..],
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        retries += 1;
                        if retries > SEND_RETRIES {
                            return Err(error);
                        }
                        std::thread::yield_now();
                    }
                    Err(error) => return Err(error),
                }
            }
            Ok(())
        }

        /// Read and discard whatever has arrived. `Err` when the launcher
        /// closed its end.
        pub fn drain(&mut self) -> io::Result<()> {
            let mut buffer = [0; 8192];
            loop {
                match self.0.read(&mut buffer) {
                    Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                    Ok(_) => {}
                    Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(()),
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    Err(error) => return Err(error),
                }
            }
        }
    }
}

#[cfg(windows)]
mod channel {
    use std::ffi::{OsStr, OsString};
    use std::fs::{File, OpenOptions};
    use std::io::{self, ErrorKind, Read, Write};
    use std::os::windows::io::AsRawHandle;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;
    use windows_sys::Win32::System::Pipes::PeekNamedPipe;

    const PIPE_PREFIX: &str = r"\\.\pipe\";

    pub struct Channel(File);

    impl Channel {
        pub fn open(name: &OsStr) -> io::Result<Self> {
            let path = if name.to_string_lossy().starts_with(PIPE_PREFIX) {
                name.to_os_string()
            } else {
                let mut path = OsString::from(PIPE_PREFIX);
                path.push(name);
                path
            };
            // The launcher keeps a spare pipe instance ready; while it swaps
            // one in, the pipe can briefly be busy.
            let mut tries = 0;
            loop {
                match OpenOptions::new().read(true).write(true).open(&path) {
                    Ok(file) => return Ok(Self(file)),
                    Err(error)
                        if tries < 4 && error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) =>
                    {
                        tries += 1;
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    Err(error) => return Err(error),
                }
            }
        }

        pub fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
            self.0.write_all(bytes)
        }

        /// Read and discard whatever has arrived without waiting. `Err` when
        /// the launcher closed its end.
        pub fn drain(&mut self) -> io::Result<()> {
            let mut buffer = [0; 8192];
            loop {
                let mut available = 0u32;
                // SAFETY: the handle is this open pipe; no buffer is passed,
                // and `available` outlives the call.
                let ok = unsafe {
                    PeekNamedPipe(
                        self.0.as_raw_handle(),
                        std::ptr::null_mut(),
                        0,
                        std::ptr::null_mut(),
                        &mut available,
                        std::ptr::null_mut(),
                    )
                };
                if ok == 0 {
                    return Err(io::Error::last_os_error());
                }
                if available == 0 {
                    return Ok(());
                }
                let want = buffer.len().min(available as usize);
                match self.0.read(&mut buffer[..want]) {
                    Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                    Ok(_) => {}
                    Err(error) => return Err(error),
                }
            }
        }
    }
}

#[cfg(not(any(unix, windows)))]
mod channel {
    use std::ffi::OsStr;
    use std::io;

    pub struct Channel;

    impl Channel {
        pub fn open(_: &OsStr) -> io::Result<Self> {
            Err(io::ErrorKind::Unsupported.into())
        }
        pub fn send(&mut self, _: &[u8]) -> io::Result<()> {
            Ok(())
        }
        pub fn drain(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;

    /// Plays the launcher's side, like the SDK's `fake_launcher.py`.
    fn launcher() -> (tempfile::TempDir, std::path::PathBuf, UnixListener) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("rl.sock");
        let listener = UnixListener::bind(&path).unwrap();
        (directory, path, listener)
    }

    fn lines(reader: &mut impl BufRead, count: usize) -> Vec<Value> {
        (0..count)
            .map(|_| {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert!(line.ends_with('\n'), "one object per line");
                serde_json::from_str(&line).unwrap()
            })
            .collect()
    }

    #[test]
    fn reports_hello_events_save_loads_and_casual_once() {
        let (_directory, path, listener) = launcher();
        let mut client = RecompAchievements::connect(path.as_os_str());
        assert!(client.is_connected());
        let (stream, _) = listener.accept().unwrap();
        let mut launcher_out = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);

        // The launcher's messages are drained without disturbing the client.
        launcher_out
            .write_all(b"{\"t\":\"quiet\"}\n{\"t\":\"list\",\"achievements\":[]}\n")
            .unwrap();
        client.frame(40);
        client.report(AchievementReport::SaveLoaded);
        client.frame(41);
        client.report(AchievementReport::Unlocked(
            Achievement::MarioZone1SmallTimed,
        ));
        client.casual("debug");
        client.casual("debug");
        client.casual("frame_step");
        client.frame(42);
        assert!(client.is_connected());

        let sent = lines(&mut reader, 5);
        assert_eq!(
            sent[0],
            json!({
                "t": "hello",
                "sdk": 1,
                "console": "gb",
                "memory": false,
                "version": env!("CARGO_PKG_VERSION"),
            })
        );
        assert_eq!(sent[1], json!({ "t": "save_loaded", "frame": 40 }));
        assert_eq!(
            sent[2],
            json!({ "t": "event", "name": "mario_zone_1_small_timed", "frame": 41 })
        );
        assert_eq!(sent[3], json!({ "t": "casual", "reason": "debug" }));
        assert_eq!(sent[4], json!({ "t": "casual", "reason": "frame_step" }));
    }

    #[test]
    fn a_closed_launcher_disconnects_quietly() {
        let (_directory, path, listener) = launcher();
        let mut client = RecompAchievements::connect(path.as_os_str());
        drop(listener.accept().unwrap());
        client.frame(1);
        assert!(!client.is_connected());
        client.event(Achievement::BeatWario);
        client.casual("debug");
    }

    #[test]
    fn no_launcher_means_no_channel() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("missing.sock");
        let mut client = RecompAchievements::connect(missing.as_os_str());
        assert!(!client.is_connected());
        client.frame(1);
        client.event(Achievement::BeatWario);
        client.report(AchievementReport::SaveLoaded);
    }
}
