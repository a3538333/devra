use clap::Parser;
use clap::Args;

#[derive(Parser)]
#[command(name = "devra", version, about = "AI-oriented dev command runtime")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(clap::Subcommand)]
pub enum Commands {
    /// Execute a capability
    Run(RunCommand),
    /// Install a plugin (local path or name; name looks in current dir first, then hub)
    Install(InstallCommand),
    /// Uninstall a plugin
    Uninstall(UninstallCommand),
    /// Check environment status
    Doctor,
    /// List installed plugins
    List,
}

#[derive(Args)]
pub struct RunCommand {
    /// Capability to run (e.g. http)
    pub capability: String,

    /// Arguments for the capability
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub args: Vec<String>,

    /// Force a specific backend (e.g. curl, native)
    #[arg(long)]
    pub backend: Option<String>,

    /// Authorize the operation for this invocation (e.g. elevate read→write)
    #[arg(long)]
    pub authorize: bool,
}

#[derive(Args)]
pub struct InstallCommand {
    /// Plugin directory path (e.g. ./my-plugin) or plugin name (e.g. redis)
    pub target: String,
}

#[derive(Args)]
pub struct UninstallCommand {
    /// Plugin name to uninstall
    pub name: String,
}
