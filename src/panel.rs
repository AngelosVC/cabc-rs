use crate::algorithm::{Config, Controller};
use anyhow::{Context, Result, ensure};
use std::{fs, path::PathBuf};
use std::{thread::sleep, time::Duration};
use zbus::blocking::{Connection, Proxy};

pub fn login<'a>(bus: &Connection, dest: &'a str) -> Result<Proxy<'a>> {
    Ok(zbus::blocking::proxy::Builder::<Proxy>::new(bus)
        .destination(dest)?
        .path("/org/freedesktop/login1/session/auto")?
        .interface("org.freedesktop.login1.Session")?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()?)
}

pub fn available(session: &Proxy) -> Result<bool> {
    Ok(session.get_property::<bool>("Active")? && !session.get_property::<bool>("LockedHint")?)
}

pub fn check_session(session: &Proxy) -> Result<()> {
    ensure!(available(session)?, "inactive or locked");
    Ok(())
}

pub struct Panel {
    pub name: String,
    pub max: u32,
    path: PathBuf,
}

impl Panel {
    pub fn apply(
        &self,
        session: &Proxy,
        cfg: &Config,
        state: &mut Controller,
        luma: f64,
    ) -> Result<()> {
        let actual = self.read()?;
        if let Some(goal) = state.target(cfg, actual, self.max, luma) {
            state.fade(cfg, actual, goal, luma, |expected, value| {
                check_session(session)?;
                if !Controller::matches(self.read()?, expected, self.max) {
                    return Ok(false);
                }
                session
                    .call::<_, _, ()>("SetBrightness", &("backlight", self.name.as_str(), value))?;
                sleep(Duration::from_millis(cfg.fade_ms / cfg.steps as u64));
                Ok(true)
            })?;
        }
        Ok(())
    }
    pub fn open(requested: &str) -> Result<Self> {
        let mut candidates = vec![];
        for e in fs::read_dir("/sys/class/backlight")? {
            let entry = e?;
            let name = entry
                .file_name()
                .into_string()
                .ok()
                .context("invalid device name")?;
            if requested == "auto" || requested == name {
                candidates.push((name, entry.path()));
            }
        }
        ensure!(
            candidates.len() == 1,
            "expected one matching backlight, set device explicitly; found {candidates:?}"
        );
        let (name, path) = candidates.pop().unwrap();
        let max = fs::read_to_string(path.join("max_brightness"))?
            .trim()
            .parse()?;
        ensure!(max > 0, "invalid max_brightness");
        Ok(Self { name, max, path })
    }
    pub fn read(&self) -> Result<u32> {
        let v = fs::read_to_string(self.path.join("brightness"))?
            .trim()
            .parse()?;
        ensure!(v <= self.max, "out of range brightness");
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct FakeLogin(PathBuf);
    #[zbus::interface(name = "org.freedesktop.login1.Session")]
    impl FakeLogin {
        #[zbus(property)]
        fn active(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn locked_hint(&self) -> bool {
            self.0.join("locked").exists()
        }
        fn set_brightness(&self, subsystem: &str, name: &str, value: u32) {
            assert_eq!((subsystem, name), ("backlight", "fake"));
            fs::write(self.0.join("brightness"), value.to_string()).unwrap();
        }
    }
    #[test]
    #[ignore = "run with dbus-run-session -- cargo test -- --ignored"]
    fn simulated_panel() -> Result<()> {
        let path = std::env::temp_dir().join(format!("cabc-test-{}", std::process::id()));
        fs::create_dir(&path)?;
        let service = zbus::blocking::connection::Builder::session()?
            .serve_at(
                "/org/freedesktop/login1/session/auto",
                FakeLogin(path.clone()),
            )?
            .build()?;
        let bus = Connection::session()?;
        let proxy = login(&bus, service.unique_name().unwrap().as_str())?;
        let panel = Panel {
            path: path.clone(),
            max: 96000,
            name: "fake".into(),
        };
        let cfg = Config {
            fade_ms: 0,
            ..Config::default()
        };
        let mut s = Controller::default();
        fs::write(path.join("brightness"), "96000")?;
        panel.apply(&proxy, &cfg, &mut s, 255.)?;
        panel.apply(&proxy, &cfg, &mut s, 0.)?;
        assert_eq!(panel.read()?, 33600);
        fs::write(path.join("locked"), "1")?;
        assert!(panel.apply(&proxy, &cfg, &mut s, 255.).is_err());
        assert_eq!(panel.read()?, 33600);
        fs::remove_file(path.join("locked"))?;
        panel.apply(&proxy, &cfg, &mut s, 255.)?;
        assert_eq!(panel.read()?, 96000);
        fs::write(path.join("brightness"), "60000")?;
        panel.apply(&proxy, &cfg, &mut s, 255.)?;
        assert_eq!(panel.read()?, 60000);
        panel.apply(&proxy, &cfg, &mut s, 0.)?;
        assert_eq!(panel.read()?, 21000);
        fs::remove_dir_all(path)?;
        Ok(())
    }
}
