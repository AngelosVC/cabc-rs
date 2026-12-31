mod algorithm;
mod backend;
mod health;
mod panel;
use algorithm::{Config, Controller};
use anyhow::{Context, Result, bail, ensure};
use std::{
    env, fs,
    io::ErrorKind,
    path::PathBuf,
    thread::sleep,
    time::{Duration, Instant},
};
use zbus::blocking::connection::Builder;

fn config() -> Result<Config> {
    let dir = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
        .context("missing HOME")?;
    let path = dir.join("cabc-rs/config.toml");
    let cfg: Config = match fs::read_to_string(&path) {
        Ok(s) => toml::from_str(&s).with_context(|| path.display().to_string())?,
        Err(e) if e.kind() == ErrorKind::NotFound => Config::default(),
        Err(e) => return Err(e.into()),
    };
    cfg.validate()?;
    Ok(cfg)
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    if matches!(cmd.as_str(), "" | "-h" | "--help") {
        println!(
            "cabc-rs {}\n  status       query daemon health\n  doctor       check panel, configuration and daemon or backend\n  sample [N]   print N luma values (read-only, daemon stopped)\n  run          control the panel via logind",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    let count = match cmd.as_str() {
        "sample" => args.next().unwrap_or_else(|| "1".into()).parse::<u32>()?,
        "doctor" | "run" | "status" => 1,
        _ => bail!("unknown command; see --help"),
    };
    ensure!(count > 0 && args.next().is_none(), "see --help");
    if cmd == "status" {
        ensure!(health::report()?, "daemon not running");
        return Ok(());
    }
    let cfg = config()?;
    if cmd == "doctor" {
        println!("{cfg:?}");
        let panel = panel::Panel::open(&cfg.device)?;
        println!("{} {}/{}", panel.name, panel.read()?, panel.max);
        if health::report()? {
            return Ok(());
        }
    }
    let interval = Duration::from_millis(cfg.interval_ms);
    if cmd != "run" {
        let source = backend::Source::open(&cfg.backend)?;
        let bus = backend::session()?;
        for i in 0..count {
            if i > 0 {
                sleep(interval);
            }
            println!("{:.2}", source.sample(&bus)?);
        }
        return Ok(());
    }
    // Fail fast on conflicting controllers before entering the reconnect loop.
    let first = backend::session()?;
    check_other_services(&first)?;
    let mut initial = Some(first);
    let mut delay = 5;
    loop {
        let started = Instant::now();
        let result = match initial.take() {
            Some(bus) => run(&cfg, interval, bus),
            None => backend::session().and_then(|bus| {
                check_other_services(&bus)?;
                run(&cfg, interval, bus)
            }),
        };
        if let Err(err) = result {
            if started.elapsed() > Duration::from_secs(120) {
                delay = 5;
            }
            eprintln!("reconnecting in {delay}s: {err:#}");
            health::watchdog();
            sleep(Duration::from_secs(delay));
            delay = (delay * 2).min(60);
        }
    }
}

fn run(cfg: &Config, interval: Duration, bus: zbus::blocking::Connection) -> Result<()> {
    let health = health::Health::publish(&bus)?;
    let source = backend::Source::open(&cfg.backend)?;
    let panel = panel::Panel::open(&cfg.device)?;
    let system = Builder::system()?
        .method_timeout(Duration::from_secs(5))
        .build()?;
    let session = panel::login(&system, "org.freedesktop.login1")?;
    let dir = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .context("missing state directory")?
        .join("cabc-rs");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}.state", panel.name));
    let mut saved = fs::read_to_string(&path).unwrap_or_default();
    let mut state = Controller::restore(&saved, panel.read()?, panel.max);
    let mut failures = 0;
    loop {
        let start = Instant::now();
        health::watchdog();
        ensure!(
            !bus.is_closed() && !system.is_closed(),
            "D-Bus disconnected"
        );
        if !panel::available(&session)? {
            health.update("locked-or-inactive");
            failures = 0;
            sleep(interval);
            continue;
        }
        let result = (|| -> Result<()> {
            let luma = source.sample(&bus)?;
            panel.apply(&session, cfg, &mut state, luma)?;
            if let Some(next) = state.snapshot()
                && next != saved
            {
                let tmp = path.with_extension("tmp");
                fs::write(&tmp, &next)?;
                fs::rename(tmp, &path)?;
                saved = next;
            }
            Ok(())
        })();
        if let Err(e) = result {
            failures += 1;
            health.update("retrying");
            if failures == 1 {
                eprintln!("paused: {e:#}");
            }
            if failures >= 3 {
                return Err(e.context("three consecutive failures"));
            }
        } else {
            if failures > 0 {
                eprintln!("resumed");
            }
            failures = 0;
            health.update("running");
        }
        sleep(interval.saturating_sub(start.elapsed()));
    }
}

fn check_other_services(bus: &zbus::blocking::Connection) -> Result<()> {
    let manager = zbus::blocking::Proxy::new(
        bus,
        "org.freedesktop.systemd1",
        "/org/freedesktop/systemd1",
        "org.freedesktop.systemd1.Manager",
    )?;
    type UnitRow = (
        String,
        String,
        String,
        String,
        String,
        String,
        zbus::zvariant::OwnedObjectPath,
        u32,
        String,
        zbus::zvariant::OwnedObjectPath,
    );
    let units: Vec<UnitRow> = manager.call(
        "ListUnitsByPatterns",
        &(
            Vec::<&str>::new(),
            vec!["cabc-native.service", "cabc4l.service"],
        ),
    )?;
    ensure!(
        units
            .iter()
            .all(|u| matches!(u.3.as_str(), "inactive" | "failed")),
        "stop the previous CABC service before running cabc-rs"
    );
    Ok(())
}
