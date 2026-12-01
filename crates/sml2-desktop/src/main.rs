#![cfg_attr(windows, windows_subsystem = "windows")]

use sml2_desktop::app::{self, Options};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let result = run();
    #[cfg(windows)]
    if let Err(error) = &result {
        rfd::MessageDialog::new()
            .set_title("Six Golden Coins")
            .set_description(error)
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
    result
}

fn run() -> Result<(), String> {
    let mut options = Options::defaults()?;
    let mut explicit_assets = false;
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        // RecompLauncher passes an optional input as one `--flag=value` argument.
        let (argument, mut inline) = match argument.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => {
                (flag.to_owned(), Some(value.to_owned()))
            }
            _ => (argument, None),
        };
        let mut value = || {
            inline
                .take()
                .or_else(|| args.next())
                .ok_or_else(|| format!("{argument} needs a value"))
        };
        match argument.as_str() {
            "--assets" => {
                options.assets = PathBuf::from(value()?);
                explicit_assets = true;
            }
            "--rom" => options.rom = Some(PathBuf::from(value()?)),
            // A skipped optional input may arrive empty: play without DX.
            "--dx" => options.dx = Some(value()?).filter(|v| !v.is_empty()).map(PathBuf::from),
            "--config" => options.paths.settings = PathBuf::from(value()?),
            "--save" => options.paths.save = PathBuf::from(value()?),
            "--no-audio" => options.audio = false,
            "--play" => options.play = true,
            "--title" => options.boot_title = true,
            "--room" => {
                let room: u8 = value()?
                    .parse()
                    .map_err(|_| "--room needs a screen number (9..14)")?;
                if !(9..=14).contains(&room) {
                    return Err("--room must be 9..=14".into());
                }
                options.play = true;
                options.room = Some(room);
            }
            "--reveal" => {
                options.play = true;
                options.reveal = true;
            }
            "--file-select" => {
                options.play = true;
                options.boot_select = true;
            }
            "--filter" => {
                options.filter = Some(value()?.parse()?);
            }
            "--fullscreen" => options.fullscreen = true,
            "--scale" => {
                let scale: u8 = value()?.parse().map_err(|_| "--scale needs 1..=8")?;
                if !(1..=8).contains(&scale) {
                    return Err("--scale needs 1..=8".into());
                }
                options.scale = Some(scale);
            }
            "--smoke-frames" => {
                let frames: u64 = value()?
                    .parse()
                    .map_err(|_| "--smoke-frames needs a positive count")?;
                if frames == 0 {
                    return Err("--smoke-frames needs a positive count".into());
                }
                options.smoke_frames = Some(frames);
            }
            "--screenshot" => options.screenshot = Some(PathBuf::from(value()?)),
            "--help" | "-h" => {
                println!(
                    "sml2 [--rom FILE] [--dx FILE] [--assets DIR] [--config FILE] [--save FILE] [--play] [--title] [--file-select] [--room 9..14] [--reveal] [--filter gray|dmg|pocket|gbc|sgb|sgb-1a..sgb-4h|amber]\n  [--scale 1..8] [--fullscreen] [--no-audio]\n  Validation: --smoke-frames N [--screenshot FILE]\n\nLaunch opens the in-game title. --play skips to the overworld.\nEsc / Controller Start: menu | F11: fullscreen | +/-: zoom\nF1: debug | F10: toolbar | F2: debug pause | F3: one tick"
                );
                return Ok(());
            }
            _ => return Err(format!("Unknown option: {argument}")),
        }
    }
    if options.screenshot.is_some() && options.smoke_frames.is_none() {
        return Err("--screenshot requires --smoke-frames".into());
    }
    options.finish_launch(explicit_assets);
    app::run(options)
}
