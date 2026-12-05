mod config;
mod engine;
mod foreground;
mod gui;
mod i18n;
mod input;
mod mapper;
mod tui;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::thread;
use std::time::{Duration, Instant};

use gilrs::{Event, EventType, Gilrs};

use crate::config::{Config, DEFAULT_CONFIG_TEMPLATE};
use crate::input::EnigoSimulator;
use crate::mapper::Mapper;

enum CliCommand {
    Gui {
        config_path: Option<PathBuf>,
        debug: bool,
    },
    Tui {
        config_path: Option<PathBuf>,
        debug: bool,
    },
    Headless {
        config_path: PathBuf,
        debug: bool,
    },
    Init {
        path: PathBuf,
        force: bool,
    },
    List,
    Version,
    Help,
}

fn parse_args() -> Result<CliCommand, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut config_path: Option<PathBuf> = None;
    let mut debug = false;
    let mut headless = false;
    let mut use_tui = false;
    let mut use_gui = false;
    let mut init = false;
    let mut force = false;
    let mut list = false;

    let mut i = 0;
    if let Some(first) = args.first().map(String::as_str) {
        match first {
            "gui" => {
                use_gui = true;
                i = 1;
            }
            "tui" => {
                use_tui = true;
                i = 1;
            }
            "cli" | "run" | "headless" => {
                headless = true;
                i = 1;
            }
            "init" => {
                init = true;
                i = 1;
            }
            "list" => {
                list = true;
                i = 1;
            }
            "help" => return Ok(CliCommand::Help),
            "version" => return Ok(CliCommand::Version),
            _ => {}
        }
    }

    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(CliCommand::Help),
            "-V" | "--version" => return Ok(CliCommand::Version),
            "--list" => list = true,
            "--debug" => debug = true,
            "--headless" => headless = true,
            "--tui" => use_tui = true,
            "--gui" => use_gui = true,
            "--init" => init = true,
            "--force" => force = true,
            "-c" | "--config" => {
                i += 1;
                if i >= args.len() {
                    return Err("Missing path after --config".to_string());
                }
                config_path = Some(PathBuf::from(&args[i]));
            }
            arg if arg.starts_with('-') => {
                return Err(format!("Unknown option: {arg}"));
            }
            arg => {
                if config_path.is_none() {
                    config_path = Some(PathBuf::from(arg));
                } else {
                    return Err(format!("Unexpected argument: {arg}"));
                }
            }
        }
        i += 1;
    }

    if list {
        return Ok(CliCommand::List);
    }

    if init {
        let path = config_path.unwrap_or_else(|| PathBuf::from("config.toml"));
        return Ok(CliCommand::Init { path, force });
    }

    if headless {
        let path = config_path.unwrap_or_else(|| PathBuf::from("config.toml"));
        Ok(CliCommand::Headless {
            config_path: path,
            debug,
        })
    } else if use_tui && !use_gui {
        Ok(CliCommand::Tui { config_path, debug })
    } else {
        Ok(CliCommand::Gui { config_path, debug })
    }
}

fn print_help() {
    println!(
        "\
petit {} - A little controller-first utility for your desktop

USAGE:
    petit [COMMAND] [OPTIONS] [CONFIG_PATH]

COMMANDS:
    gui [CONFIG_PATH]       Launch the graphical interface (default)
    tui [CONFIG_PATH]       Launch the terminal interface (ratatui + crossterm)
    cli [CONFIG_PATH]       Run headless in CLI mode (alias: run)
    init [CONFIG_PATH]      Write a default config.toml template
    list                    List currently connected gamepads and exit
    help                    Print this help message

OPTIONS:
    -c, --config <PATH>     Specify TOML config file path
    --force                 Overwrite existing file when used with init
    --debug                 Log all incoming gamepad events to stdout
    -V, --version           Print version information
    -h, --help              Print this help message",
        env!("CARGO_PKG_VERSION")
    );
}

fn cmd_init(path: &PathBuf, force: bool) -> Result<(), String> {
    if path.exists() && !force {
        return Err(format!(
            "File '{}' already exists. Pass --force to overwrite.",
            path.display()
        ));
    }
    fs::write(path, DEFAULT_CONFIG_TEMPLATE)
        .map_err(|e| format!("Failed to write '{}': {e}", path.display()))?;
    println!("Wrote default config template to '{}'", path.display());
    Ok(())
}

fn cmd_list() -> Result<(), String> {
    let gilrs = Gilrs::new().map_err(|e| format!("Failed to initialize gilrs: {e}"))?;
    let mut found = false;
    for (id, gamepad) in gilrs.gamepads() {
        found = true;
        println!(
            "  [{}] {} (connected: {}, power: {:?})",
            usize::from(id),
            gamepad.name(),
            gamepad.is_connected(),
            gamepad.power_info()
        );
    }
    if !found {
        println!("No gamepads detected.");
    }
    Ok(())
}

fn cmd_headless(config_path: PathBuf, debug: bool) -> Result<(), String> {
    let mut config = Config::from_file(&config_path).map_err(|e| e.to_string())?;
    if debug {
        config.general.log_events = true;
    }

    let poll_rate_hz = config.general.poll_rate_hz;
    let gamepad_index = config.general.gamepad_index;
    let log_events = config.general.log_events;

    let mut gilrs = Gilrs::new().map_err(|e| format!("Failed to initialize gilrs: {e}"))?;
    let sim = EnigoSimulator::new()?;

    println!("petit started (headless)");
    println!("  Config:    {}", config_path.display());
    println!("  Poll rate: {} Hz", poll_rate_hz);
    if let Some(idx) = gamepad_index {
        println!("  Gamepad:   index #{idx}");
    } else {
        println!("  Gamepad:   all connected");
    }

    let mut count = 0usize;
    for (id, gamepad) in gilrs.gamepads() {
        count += 1;
        println!("  Detected [{}]: {}", usize::from(id), gamepad.name());
    }
    if count == 0 {
        println!("  Waiting for a gamepad to connect...");
    }
    println!("Press Ctrl+C to stop.");

    let mut mapper = Mapper::new(config, sim);
    let tick_duration = Duration::from_secs_f64(1.0 / f64::from(poll_rate_hz));
    let mut last_tick = Instant::now();

    loop {
        while let Some(Event { id, event, .. }) = gilrs.next_event() {
            let idx = usize::from(id);
            if let Some(target_idx) = gamepad_index {
                if idx != target_idx {
                    continue;
                }
            }

            if log_events {
                println!("[gamepad {idx}] {event:?}");
            } else {
                match event {
                    EventType::Connected => {
                        let name = gilrs.gamepad(id).name().to_string();
                        println!("Gamepad connected [{}]: {}", idx, name);
                    }
                    EventType::Disconnected => {
                        println!("Gamepad disconnected [{}]", idx);
                    }
                    _ => {}
                }
            }

            mapper.handle_event(event);
        }

        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32();
        last_tick = now;

        mapper.tick(dt);

        let elapsed = Instant::now().duration_since(now);
        if let Some(remaining) = tick_duration.checked_sub(elapsed) {
            thread::sleep(remaining);
        }
    }
}

fn main() {
    let result = match parse_args() {
        Ok(CliCommand::Help) => {
            print_help();
            Ok(())
        }
        Ok(CliCommand::Version) => {
            println!("petit {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Ok(CliCommand::Init { path, force }) => cmd_init(&path, force),
        Ok(CliCommand::List) => cmd_list(),
        Ok(CliCommand::Headless { config_path, debug }) => cmd_headless(config_path, debug),
        Ok(CliCommand::Tui { config_path, debug }) => tui::run_tui(config_path, debug),
        Ok(CliCommand::Gui { config_path, debug }) => gui::run_gui(config_path, debug),
        Err(e) => Err(e),
    };

    if let Err(err) = result {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}
