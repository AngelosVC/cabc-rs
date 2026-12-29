mod algorithm;
mod backend;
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
            "cabc-rs {}\n  doctor       check panel, configuration and backend\n  sample [N]   print N luma values (read-only)\n  run          control the panel via logind",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    let count = match cmd.as_str() {
        "sample" => args.next().unwrap_or_else(|| "1".into()).parse::<u32>()?,
        "doctor" | "run" => 1,
        _ => bail!("unknown command; see --help"),
    };
    ensure!(count > 0 && args.next().is_none(), "see --help");
    let cfg = config()?;
    if cmd == "doctor" {
        println!("{cfg:?}");
        let panel = panel::Panel::open(&cfg.device)?;
        println!("{} {}/{}", panel.name, panel.read()?, panel.max);
    }
    let source = backend::Source::open(&cfg.backend)?;
    let bus = backend::session()?;
    let interval = Duration::from_millis(cfg.interval_ms);
    if cmd != "run" {
        for i in 0..count {
            if i > 0 {
                sleep(interval);
            }
            println!("{:.2}", source.sample(&bus)?);
        }
        return Ok(());
    }
    check_other_services(&bus)?;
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
    let mut paused = false;
    loop {
        let start = Instant::now();
        let result = (|| -> Result<()> {
            panel::check_session(&session)?;
            let luma = source.sample(&bus)?;
            panel.apply(&session, &cfg, &mut state, luma)?;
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
            if !paused {
                eprintln!("paused: {e:#}");
            }
            paused = true;
        } else if paused {
            eprintln!("resumed");
            paused = false;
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
