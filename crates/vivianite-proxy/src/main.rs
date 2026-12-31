use std::process::ExitCode;
use vivianite_proxy::config::Config;

const USAGE: &str = "Usage: vivianite --config <config.json>";

fn main() -> ExitCode {
    // Gate limits the memory of vialite with options for its Java. There is nothing here that they could mean.
    let arguments = std::env::args().skip(1).filter(|it| !it.starts_with("-X") && !it.starts_with("-D")).collect::<Vec<_>>();
    let [option, path] = &arguments[..] else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if option != "--config" {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    match run(path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("ERROR {reason}");
            ExitCode::FAILURE
        }
    }
}

fn run(path: &str) -> Result<(), String> {
    let config = std::fs::read_to_string(path).map_err(|it| format!("can't read {path}: {it}"))?;
    let config = Config::parse(&config).map_err(|it| format!("{path}: {it}"))?;
    if config.backends.is_empty() {
        return Err(format!("{path}: there are no backends"));
    }
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(4);
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(threads).enable_all().build();
    runtime.map_err(|it| it.to_string())?.block_on(async {
        let mut running = Vec::new();
        for listener in vivianite_proxy::listen(config).await? {
            let address = listener.address().map_err(|it| it.to_string())?;
            eprintln!("INFO backend {:?}: {address}", listener.name());
            running.push(tokio::spawn(listener.run()));
        }
        for it in running {
            it.await.map_err(|it| it.to_string())?;
        }
        Ok(())
    })
}
