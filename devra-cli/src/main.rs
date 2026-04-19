mod cli;
mod commands;
mod error;
mod output;
mod plugins;
mod runtime;

use clap::Parser;

fn main() {
    let cli = cli::Cli::parse();
    let runtime = runtime::Runtime::new();

    let exit_code = match cli.command {
        cli::Commands::Run(cmd) => {
            let backend = cmd.backend.as_deref();
            commands::run_cmd::execute(&runtime, &cmd.capability, &cmd.args, backend, cmd.authorize)
        }
        cli::Commands::Install(cmd) => commands::install::execute(&cmd.target),
        cli::Commands::Uninstall(cmd) => commands::uninstall::execute(&cmd.name),
        cli::Commands::Doctor => commands::doctor::execute(),
        cli::Commands::List => commands::list::execute(&runtime),
    };

    std::process::exit(exit_code);
}
