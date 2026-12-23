// Pas de fenêtre de console sous Windows quand on lance l'application.
#![cfg_attr(windows, windows_subsystem = "windows")]

use calendrier_auto::{cli, ui};
use std::process::ExitCode;

/// Rattache la sortie texte au terminal d'où le programme est lancé.
fn rattacher_console() {
    #[cfg(windows)]
    // SAFETY : appel sans pointeur ; un échec (pas de terminal) est sans effet.
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        let Err(e) = ui::lancer() else { return ExitCode::SUCCESS };
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    rattacher_console();
    match cli::executer(&args) {
        Ok(texte) => {
            print!("{texte}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
