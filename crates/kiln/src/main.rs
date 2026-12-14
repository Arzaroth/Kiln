mod project;
use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
#[command(name = "Kiln", version, arg_required_else_help = true)]
struct Cli {
    #[arg(long, conflicts_with = "update")]
    check_update: bool,
    #[arg(long)]
    update: bool,
}

fn main() -> Result<()> {
    let args = Cli::parse();
    if args.update {
        project::apply()?;
    } else {
        println!("{}", project::status(args.check_update)?);
    }
    Ok(())
}
