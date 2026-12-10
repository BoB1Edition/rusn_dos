// Ver: 5 File: ./src/main.rs
use clap::{Parser, Subcommand};
use std::{env, error::Error, path::PathBuf};

mod app;
mod stdin_bridge;

#[derive(Debug, Parser)]
#[command(name = "rusn_dos")]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
    #[arg(short, long, value_name = "FILE")]
    config: Option<PathBuf>,
    #[arg(long)]
    no_log: bool,
    #[arg(short, long)]
    graphics: bool,
    #[arg(long)]
    no_stdin_keys: bool,
    #[arg(long, value_name = "X=PATH[,ro]")]
    mount: Vec<String>,
    #[arg(long, value_name = "N")]
    max_call_depth: Option<u16>,
    #[arg(long, value_name = "FMT")]
    log_format: Option<String>,
    #[arg(long, value_name = "FMT")]
    stop_format: Option<String>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Win {
        #[arg(short, long, default_value = "./")]
        workdir: PathBuf,
    },
    #[command(disable_help_flag = true)]
    Run {
        program: Option<PathBuf>,
        #[arg(short = 's', long = "startdir")]
        startdir: Option<PathBuf>,
        #[arg(short = 'w', long = "workdir")]
        workdir: Option<PathBuf>,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        program_args: Vec<String>,
    },
}

fn main() -> Result<(), Box<dyn Error>> {
    let code = match run_main() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {}", e);
            1
        }
    };
    std::process::exit(code as i32);
}

fn non_empty(s: &str) -> Option<&str> {
    let t = s.trim();
    if t.is_empty() { None } else { Some(t) }
}

fn init_logger_early() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("trace")).init();
}

/// Зажим уровня до [log] level. RUST_LOG — явный override пользователя.
fn level_filter(level: &str) -> log::LevelFilter {
    match level.trim().to_ascii_lowercase().as_str() {
        "off" => log::LevelFilter::Off,
        "error" => log::LevelFilter::Error,
        "warn" => log::LevelFilter::Warn,
        "info" => log::LevelFilter::Info,
        "debug" => log::LevelFilter::Debug,
        _ => log::LevelFilter::Trace,
    }
}

fn apply_log_level(level: &str) {
    if env::var_os("RUST_LOG").is_none() {
        log::set_max_level(level_filter(level));
    }
}

fn apply_cli_overrides(cli: &Cli, app: &mut app::App) -> Result<(), Box<dyn Error>> {
    if let Some(f) = &cli.log_format {
        app.log.log_format = f.clone();
    }
    if let Some(f) = &cli.stop_format {
        app.log.stop_report = f.clone();
    }
    if let Some(d) = cli.max_call_depth {
        app.run.max_call_depth = d;
    }
    for m in &cli.mount {
        app.upsert_mount(m)?;
    }
    Ok(())
}

fn run_main() -> Result<u8, Box<dyn Error>> {
    let cli = Cli::parse();
    init_logger_early();
    let mut app = app::App::load_from_file(cli.config.clone())?;
    apply_cli_overrides(&cli, &mut app)?;
    app.validate()?;
    apply_log_level(&app.log.level);

    match cli.command {
        Some(Commands::Win { workdir }) => {
            let _ = env::set_current_dir(&workdir);
            app.run_window()
        }
        Some(Commands::Run {
            program,
            startdir,
            workdir,
            program_args,
        }) => {
            let program = program
                .or_else(|| non_empty(&app.run.program).map(PathBuf::from))
                .ok_or("program not specified: передайте путь или задайте [run] program")?;
            let startdir = startdir
                .unwrap_or_else(|| PathBuf::from(non_empty(&app.run.startdir).unwrap_or("./")));
            let workdir = workdir
                .unwrap_or_else(|| PathBuf::from(non_empty(&app.run.workdir).unwrap_or("./")));
            let args = if program_args.is_empty() {
                app.run.args.clone()
            } else {
                program_args
            };
            if cli.graphics {
                app.run_with_graphics(
                    program,
                    startdir,
                    workdir,
                    cli.no_log,
                    cli.no_stdin_keys,
                    app.run.max_call_depth,
                    args,
                )
            } else {
                app.run(
                    program,
                    startdir,
                    workdir,
                    cli.no_log,
                    cli.no_stdin_keys,
                    app.run.max_call_depth,
                    args,
                )
            }
        }
        None => app.run_window(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_overrides_config() {
        let cli = Cli::try_parse_from([
            "rusn_dos",
            "--log-format",
            "fixed",
            "--stop-format",
            "text",
            "--max-call-depth",
            "7",
            "--mount",
            "D=./x,ro",
            "run",
            "p.com",
        ])
        .unwrap();
        let mut app = app::App::default();
        apply_cli_overrides(&cli, &mut app).unwrap();
        assert_eq!(app.log.log_format, "fixed");
        assert_eq!(app.log.stop_report, "text");
        assert_eq!(app.run.max_call_depth, 7);
        let d = app.drivers.iter().find(|d| d.letter == "D").unwrap();
        assert!(d.read_only);
    }

    #[test]
    fn log_level_mapping() {
        assert_eq!(level_filter(" OFF "), log::LevelFilter::Off);
        assert_eq!(level_filter("Error"), log::LevelFilter::Error);
        assert_eq!(level_filter("warn"), log::LevelFilter::Warn);
        assert_eq!(level_filter("info"), log::LevelFilter::Info);
        assert_eq!(level_filter("debug"), log::LevelFilter::Debug);
        assert_eq!(level_filter("trace"), log::LevelFilter::Trace);
    }
}
