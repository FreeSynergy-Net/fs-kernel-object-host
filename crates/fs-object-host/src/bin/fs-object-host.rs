//! The program `fs-object-host --module <name>`: the one host that serves the kinds a module ships as a sheet, with no code of the
//! module's own. All of it is in the library and in the shell of every module service.
//!
//! Pattern: Facade - one call, with the owner source of the installation (the kernel's own client). The service stays up while it waits for its owner.

use std::path::PathBuf;
use std::process::ExitCode;

use fs_kernel_service_shell::installation_source;
use fs_kernel_service_shell::{Words, serve_late};
use fs_object_host::{HostService, MODULES_DIR};

/// What the start says of the host itself: the module (`--module`) and the folder of the modules (`--modules`, default the system
/// one), and the words without them (the shell refuses a word it does not know).
struct Own {
    module: String,
    modules: PathBuf,
    words: Words,
}

fn own_of(args: Vec<std::ffi::OsString>) -> Option<Own> {
    let mut module = None;
    let mut modules = PathBuf::from(MODULES_DIR);
    let mut rest = Vec::new();
    let mut words = args.into_iter();
    while let Some(word) = words.next() {
        if word == "--module" {
            module = words.next().and_then(|v| v.into_string().ok());
        } else if word == "--modules" {
            modules = words.next().map(PathBuf::from)?;
        } else {
            rest.push(word);
        }
    }
    module.map(|module| Own {
        module,
        modules,
        words: rest.into_iter().collect(),
    })
}

/// `fs-object-host kit <module folder>`: the generated kit of a sheet. One line per row; exit 0 all ok, 1 a row failed, 2 the sheet could
/// not be read, 3 the sheet is no start.
fn kit(args: &[std::ffi::OsString]) -> ExitCode {
    let (checkout, folder) = match args {
        [flag, folder] if flag == "--checkout" => (true, folder),
        [folder] => (false, folder),
        _ => {
            eprintln!(
                "fs-object-host kit [--checkout] <module folder> (the folder holds catalog/commands.json; --checkout runs over your own checkout, never as root)"
            );
            return ExitCode::from(2);
        }
    };
    let folder = PathBuf::from(folder);
    let outcome = if checkout {
        fs_object_host::run_kit_checkout(&folder)
    } else {
        fs_object_host::run_kit(&folder)
    };
    print!("{}", outcome.text());
    ExitCode::from(outcome.code())
}

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|word| word == "--version") {
        println!("fs-object-host {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.first().is_some_and(|word| word == "kit") {
        return kit(&args[1..]);
    }
    let Some(own) = own_of(std::env::args_os().skip(1).collect()) else {
        eprintln!(
            "fs-object-host: --module <name> [--modules DIR] says which module's sheet is served (the folder must be a system place)"
        );
        return ExitCode::from(2);
    };
    let running = std::env::current_exe().unwrap_or_default();
    if let Some(words) = fs_object_host::program_refusal(&own.module) {
        eprintln!("{words}");
        return ExitCode::from(2);
    }
    let service = match HostService::new(&own.module, own.modules) {
        Ok(service) => service,
        Err(why) => {
            eprintln!("fs-object-host: --module: {why}");
            return ExitCode::from(2);
        }
    };
    serve_late(
        service,
        own.words,
        installation_source(&running),
        std::io::stderr(),
    )
}
