use ray::plan::{plan, Action};
use ray::{exec, search, self_update, RayError, HELP};
use std::process;

fn main() {
    env_logger::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        // winget already explained its own failure; only add a short note.
        if exec::color_stderr() {
            eprintln!("\x1b[1;31merror:\x1b[0m {e}");
        } else {
            eprintln!("error: {e}");
        }
        process::exit(e.exit_code());
    }
}

fn run(args: &[String]) -> Result<(), RayError> {
    match plan(args)? {
        Action::Help => {
            print!("{HELP}");
            Ok(())
        }
        Action::Version => {
            println!("ray {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Action::SelfUpdate => self_update::run(),
        Action::Interactive { terms, dry_run } => search::interactive(&terms, dry_run),
        Action::Run {
            invocations,
            dry_run,
        } => exec::run_all(&invocations, dry_run),
    }
}
