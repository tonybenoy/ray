use ray::plan::{plan, Action};
use ray::{completions, exec, owns, search, self_update, ui, RayError, HELP};
use std::process;

fn main() {
    env_logger::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        let msg = e.to_string();
        if !msg.is_empty() {
            ui::error(&msg);
        }
        process::exit(e.exit_code());
    }
}

fn run(args: &[String]) -> Result<(), RayError> {
    let env_backend = std::env::var("RAY_BACKEND").ok();
    match plan(args, env_backend.as_deref())? {
        Action::Help => {
            print!("{HELP}");
            Ok(())
        }
        Action::Version { backend } => {
            println!("ray {}", env!("CARGO_PKG_VERSION"));
            match ray::query::version(backend) {
                Ok(v) => println!("{} {}", backend.name(), v),
                Err(_) => println!("{} not found", backend.name()),
            }
            Ok(())
        }
        Action::SelfUpdate => self_update::run(),
        Action::Completions { shell } => {
            print!("{}", completions::script(&shell)?);
            Ok(())
        }
        Action::Complete { position, line } => completions::complete(position, &line),
        Action::Interactive {
            backend,
            terms,
            dry_run,
        } => search::interactive(backend, &terms, dry_run),
        Action::Run {
            backend,
            steps,
            dry_run,
        } => exec::run_all(backend, &steps, dry_run),
        Action::Names {
            backend,
            query,
            args,
            dry_run,
        } => {
            if dry_run {
                println!(
                    "{}",
                    exec::display(backend, &backend.names_command(query, &args))
                );
                Ok(())
            } else {
                ui::print_names(backend, query, &args)
            }
        }
        Action::Stats { backend } => ui::print_stats(backend),
        Action::Owns { paths } => owns::run(&paths),
    }
}
