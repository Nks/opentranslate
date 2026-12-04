mod a11y_startup;
mod actionable;
mod appctl;
mod combo;
mod coreconfig;
mod data;
mod delegation;
mod events;
mod evidence;
mod exec;
mod fake;
mod focus_walk;
mod gating;
mod inspect;
mod keyboard;
mod lane;
mod node;
mod pickfile;
mod popover;
mod procctl;
mod results;
mod run;
mod rundir;
mod scenario;
mod scenario_load;
#[cfg(test)]
mod scenario_tests;
mod session_windows;
mod spec;
mod step_load;
mod steps;
mod supervise;
mod teardown;
mod timeouts;
mod tree;
mod tree_walk;
mod verbs;
mod verbs_history;
mod verbs_provider;
mod verbs_select;
mod verbs_value;
mod visibility;
mod walk;
#[cfg(test)]
mod walk_abort_tests;

use std::path::PathBuf;

use tokio::runtime::Builder;

use crate::results::{default_results_path, run_id_from_env};
use crate::run::RunOptions;

pub struct Args {
    pub command: String,
    pub flags: Vec<(String, String)>,
    pub rest: Vec<String>,
}

fn parse_args() -> Args {
    let mut argv = std::env::args().skip(1);
    let command = argv.next().unwrap_or_default();
    let mut flags = Vec::new();
    let mut rest = Vec::new();
    while let Some(arg) = argv.next() {
        if let Some(name) = arg.strip_prefix("--") {
            let value = argv.next().unwrap_or_default();
            flags.push((name.to_owned(), value));
        } else {
            rest.push(arg);
        }
    }
    Args {
        command,
        flags,
        rest,
    }
}

fn flag(flags: &[(String, String)], name: &str) -> Option<String> {
    flags
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.clone())
}

fn main() -> std::process::ExitCode {
    let args = parse_args();
    let runtime = match Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("scenario-linux: runtime setup failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    match args.command.as_str() {
        "run" => match runtime.block_on(main_run(args)) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("scenario-linux: {error}");
                std::process::ExitCode::FAILURE
            }
        },
        "supervise" => match runtime.block_on(main_supervise(args)) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("scenario-linux supervisor: {error}");
                std::process::ExitCode::FAILURE
            }
        },
        "inspect-history" => match main_inspect_history(&args) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("scenario-linux inspect: {error}");
                std::process::ExitCode::FAILURE
            }
        },
        other => {
            eprintln!(
                "usage: opentranslate-scenario-linux run [--root <dir>] [--group main] [--include a,b] [--app <bin>] [--fake-provider <bin>] | supervise --spec <file> [--watch <pid>] | inspect-history --xdg <dir>"
            );
            let _ = other;
            std::process::ExitCode::FAILURE
        }
    }
}

fn main_inspect_history(args: &Args) -> Result<(), String> {
    let xdg =
        flag(&args.flags, "xdg").ok_or_else(|| "inspect-history needs --xdg <dir>".to_owned())?;
    let summary = inspect::history_summary(std::path::Path::new(&xdg))?;
    println!("{summary}");
    Ok(())
}

async fn main_run(args: Args) -> Result<(), String> {
    let root = match flag(&args.flags, "root") {
        Some(value) => PathBuf::from(value),
        None => std::env::current_dir()
            .map_err(|error| format!("cannot resolve the working directory: {error}"))?,
    };
    let group = flag(&args.flags, "group").unwrap_or_else(|| "main".to_owned());
    let include = flag(&args.flags, "include").map_or_default(|value| {
        value
            .split(',')
            .filter(|entry| !entry.is_empty())
            .map(str::to_owned)
            .collect::<Vec<String>>()
    });
    let group_file = if let Some(path) = flag(&args.flags, "scenario-file") {
        PathBuf::from(path)
    } else {
        let candidate = data::scenarios_dir(&root).join(format!("{group}.json"));
        if !candidate.exists() {
            return Err(data::MissingScenarioGroup { path: candidate }.to_string());
        }
        candidate
    };
    let options = RunOptions {
        root: root.clone(),
        group_file,
        include,
        app_bin: flag(&args.flags, "app").map_or_else(
            || root.join("rust/target/release/opentranslate-linux"),
            PathBuf::from,
        ),
        fake_provider_bin: match flag(&args.flags, "fake-provider") {
            Some(path) => PathBuf::from(path),
            None => default_fake_provider_path()?,
        },
        results_path: resolve_results_path(&args.flags, &root),
        dbus_binary: flag(&args.flags, "dbus").unwrap_or_else(|| "dbus-run-session".to_owned()),
        dump_steps: flag(&args.flags, "dump-steps").is_some_and(|value| value == "true"),
    };
    run::run(options).await
}

fn default_fake_provider_path() -> Result<PathBuf, String> {
    let own_exe =
        std::env::current_exe().map_err(|error| format!("cannot resolve own path: {error}"))?;
    let own_dir = own_exe
        .parent()
        .ok_or_else(|| "cannot resolve own directory".to_owned())?;
    Ok(own_dir.join("opentranslate-fake-provider"))
}

fn resolve_results_path(flags: &[(String, String)], root: &std::path::Path) -> PathBuf {
    if let Some(explicit) = flag(flags, "results") {
        return PathBuf::from(explicit);
    }
    if let Some(explicit) = std::env::var("SCENARIO_RESULTS_FILE")
        .ok()
        .filter(|value| !value.is_empty())
    {
        return PathBuf::from(explicit);
    }
    let run_id = flag(flags, "run-id")
        .or_else(|| std::env::var("SCENARIO_RUN_ID").ok())
        .filter(|value| !value.is_empty());
    default_results_path(root, &run_id_from_env(run_id, results::now_ms()))
}

async fn main_supervise(args: Args) -> Result<(), String> {
    let spec = if let Some(path) = flag(&args.flags, "spec") {
        path
    } else {
        args.rest
            .first()
            .cloned()
            .ok_or_else(|| "supervise needs --spec <file>".to_owned())?
    };
    let watch = flag(&args.flags, "watch")
        .filter(|value| !value.is_empty())
        .map(|value| {
            value
                .parse::<u32>()
                .map_err(|error| format!("supervise: bad --watch {value}: {error}"))
        })
        .transpose()?;
    let sweeps: Vec<u32> = args
        .flags
        .iter()
        .filter(|(key, _)| key == "sweep")
        .filter_map(|(_, value)| value.parse::<u32>().ok())
        .collect();
    supervise::supervise(&spec, watch, sweeps).await
}
