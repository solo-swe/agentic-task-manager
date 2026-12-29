//! Writes the types the dashboard sends atm as TypeScript to the file its one argument names (`cargo make types`
//! runs it, before the dashboard is built: ATM-1195), its folder made if missing. A file that holds them already is
//! left as it is, so the dashboard's build sees no change in it (ATM-1370).

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("export-types: name the TypeScript file to write");
        return ExitCode::FAILURE;
    };
    let written = atm_lib::page_types::page_typescript()
        .map_err(|e| e.to_string())
        .and_then(|text| {
            if std::fs::read_to_string(&path).is_ok_and(|held| held == text) {
                return Ok(());
            }
            let folder = path.parent().filter(|f| !f.as_os_str().is_empty());
            folder
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, text))
                .map_err(|e| e.to_string())
        });
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("export-types: {}: {e}", path.display());
            ExitCode::FAILURE
        }
    }
}
