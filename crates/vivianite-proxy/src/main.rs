use std::process::ExitCode;
use vivianite_proxy::arguments::{Arguments, USAGE, versions};
use vivianite_proxy::config::Config;

fn main() -> ExitCode {
    let config = match Arguments::parse(std::env::args().skip(1)) {
        Ok(Arguments::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Arguments::Version) => {
            println!("vivianite {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Arguments::Versions) => {
            println!("{}", versions());
            return ExitCode::SUCCESS;
        }
        Ok(Arguments::File(path)) => read(&path),
        Ok(Arguments::Config(config)) => Ok(config),
        Err(reason) => {
            eprintln!("ERROR {reason}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match config.and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("ERROR {reason}");
            ExitCode::FAILURE
        }
    }
}

fn read(path: &str) -> Result<Config, String> {
    let config = std::fs::read_to_string(path).map_err(|it| format!("can't read {path}: {it}"))?;
    let config = Config::parse(&config).map_err(|it| format!("{path}: {it}"))?;
    if config.backends.is_empty() { Err(format!("{path}: there are no backends")) } else { Ok(config) }
}

fn run(config: Config) -> Result<(), String> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(4);
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(threads).enable_all().build();
    runtime.map_err(|it| it.to_string())?.block_on(async {
        for listener in vivianite_proxy::listen(config).await? {
            let address = listener.address().map_err(|it| it.to_string())?;
            eprintln!("INFO backend {:?}: {address}", listener.name());
            tokio::spawn(listener.run());
        }
        asked_to_stop().await.map_err(|it| it.to_string())
    })
}

/// As the first process of a container, a program only ends by a signal that it listens to
#[cfg(unix)]
async fn asked_to_stop() -> std::io::Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    tokio::select! {
        it = tokio::signal::ctrl_c() => it,
        _ = terminate.recv() => Ok(()),
    }
}

#[cfg(not(unix))]
async fn asked_to_stop() -> std::io::Result<()> {
    tokio::signal::ctrl_c().await
}
