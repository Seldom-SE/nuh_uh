use std::ops::{BitAnd, BitOr};
use std::time::Duration;

use anyhow::{Error, Result, anyhow};
use chrono::{Local, NaiveTime};
use directories::ProjectDirs;
use nix::{
    sys::signal::{Signal, kill},
    unistd::Pid,
};
use procfs::process::all_processes;
use ron::from_str;
use serde::Deserialize;
use tokio::{fs::read_to_string, main, time::interval};

#[derive(Deserialize)]
struct Config<T> {
    start: T,
    end: T,
    processes: Vec<String>,
}

#[main]
async fn main() {
    let config = match get_config().await {
        Ok(config) => config,
        Err(err) => {
            eprintln!("when getting config: {err}");
            return;
        }
    };

    loop {
        let Err(err) = run(&config).await;
        eprintln!("when running: {}", err);
    }
}

async fn get_config() -> Result<Config<NaiveTime>> {
    let path = ProjectDirs::from("", "", "nuh_uh")
        .ok_or_else(|| anyhow!("failed to get config directory path"))?
        .config_dir()
        .join("config.ron");

    let config = from_str::<Config<String>>(
        &read_to_string(&path)
            .await
            .map_err(|err| anyhow!("when reading {}: {err}", path.display()))?,
    )
    .map_err(|err| anyhow!("when parsing config: {err}"))?;

    Ok(Config {
        start: config
            .start
            .parse()
            .map_err(|err| anyhow!("when parsing start time: {err}"))?,
        end: config
            .end
            .parse()
            .map_err(|err| anyhow!("when parsing end time: {err}"))?,
        processes: config
            .processes
            .into_iter()
            .map(|program| program.to_lowercase())
            .collect(),
    })
}

enum Never {}

async fn run(config: &Config<NaiveTime>) -> Result<Never, Error> {
    let mut interval = interval(Duration::from_secs(5));

    loop {
        interval.tick().await;
        let now = Local::now().time();

        if if config.start < config.end {
            bool::bitor
        } else {
            bool::bitand
        }(now < config.start, now >= config.end)
        {
            continue;
        }

        for process in all_processes().map_err(|err| anyhow!("when getting processes: {err}"))? {
            if let Ok(process) = process
                && let Ok(stat) = process.stat()
                && config
                    .processes
                    .iter()
                    .any(|program| stat.comm.to_lowercase().contains(program))
                && let Err(err) = kill(Pid::from_raw(process.pid), Signal::SIGKILL)
            {
                eprintln!("when killing process: {err}");
            }
        }
    }
}
