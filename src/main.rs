//! Entry point: a small hand-rolled CLI that selects between the local TUI,
//! the SSH server and a configuration check.

use std::path::Path;
use std::process::ExitCode;

use ssh_portfolio::config::{self, ServerConfig};
use ssh_portfolio::{profile, ssh, tui};

const HELP: &str = "\
ssh-portfolio — an interactive developer portfolio over SSH

USAGE:
    portfolio [COMMAND]

COMMANDS:
    --local          Run the TUI in the current terminal (default)
    --server         Run the SSH server
    --check-config   Validate configuration and profile, then exit
    --help           Show this help

ENVIRONMENT:
    SSH_HOST                Bind address        (default 127.0.0.1)
    SSH_PORT                Bind port           (default 2222)
    SSH_USERNAME            Allowed SSH user    (default: any)
    SSH_HOST_KEY_PATH       Host key file       (default ./keys/host_key)
    AUTHORIZED_KEYS_PATH    authorized_keys     (default: none = open access)
    SSH_MAX_SESSIONS        Concurrent sessions (default 32)
    PROFILE_PATH            Profile TOML        (default ./data/profile.toml)

A .env file in the working directory is loaded automatically.
";

enum Command {
    Local,
    Server,
    CheckConfig,
    Help,
}

fn parse_args() -> Result<Command, String> {
    let mut args = std::env::args().skip(1);
    let command = match args.next().as_deref() {
        None | Some("--local") => Command::Local,
        Some("--server") => Command::Server,
        Some("--check-config") => Command::CheckConfig,
        Some("--help") | Some("-h") => Command::Help,
        Some(other) => return Err(format!("unknown argument: {other}")),
    };
    if let Some(extra) = args.next() {
        return Err(format!("unexpected argument: {extra}"));
    }
    Ok(command)
}

fn main() -> ExitCode {
    config::load_dotenv(Path::new(".env"));

    let command = match parse_args() {
        Ok(command) => command,
        Err(message) => {
            eprintln!("error: {message}\n\n{HELP}");
            return ExitCode::FAILURE;
        }
    };

    match command {
        Command::Help => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Command::Local => run_local(),
        Command::Server => run_server(),
        Command::CheckConfig => check_config(),
    }
}

fn run_local() -> ExitCode {
    // In local mode keep logs out of the TUI: only errors, to stderr.
    init_tracing("error");

    let profile_path = config::profile_path_from_env();
    let profile = match profile::load(&profile_path) {
        Ok(profile) => profile,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };

    match tui::run_local(profile) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_server() -> ExitCode {
    init_tracing("info");

    let config = match ServerConfig::from_env() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let profile = match profile::load(&config.profile_path) {
        Ok(profile) => profile,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };

    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("error: failed to start async runtime: {error}");
            return ExitCode::FAILURE;
        }
    };

    match runtime.block_on(ssh::run(config, profile)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn check_config() -> ExitCode {
    init_tracing("warn");

    let config = match ServerConfig::from_env() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("configuration error: {error}");
            return ExitCode::FAILURE;
        }
    };

    match profile::load(&config.profile_path) {
        Ok(profile) => {
            println!("configuration OK");
            println!("  bind address     : {}", config.addr);
            println!(
                "  username         : {}",
                config.username.as_deref().unwrap_or("(any)")
            );
            println!("  host key         : {}", config.host_key_path.display());
            println!(
                "  authorized keys  : {}",
                config
                    .authorized_keys_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "(none — open access)".into())
            );
            println!("  profile          : {}", config.profile_path.display());
            println!(
                "  profile contents : {} ({}), {} projects, {} roles, {} skill groups",
                profile.name,
                profile.title,
                profile.projects.len(),
                profile.experience.len(),
                profile.skills.len()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("profile error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn init_tracing(default_level: &str) {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(format!("ssh_portfolio={default_level},russh=warn")));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
}
