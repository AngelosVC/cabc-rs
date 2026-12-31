use crate::backend;
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::blocking::Connection;

const PATH: &str = "/org/cabcrs/Status";
const NAME: &str = "org.cabcrs.Client";

#[derive(Clone)]
pub struct Health(Arc<Mutex<(&'static str, Instant)>>);

impl Health {
    pub fn publish(bus: &Connection) -> Result<Self> {
        let health = Self(Arc::new(Mutex::new(("starting", Instant::now()))));
        bus.object_server().at(PATH, health.clone())?;
        Ok(health)
    }

    pub fn update(&self, phase: &'static str) {
        *self.0.lock().unwrap() = (phase, Instant::now());
    }
}

#[zbus::interface(name = "org.cabcrs.Status")]
impl Health {
    fn report(&self) -> (String, u64, String) {
        let (phase, last) = *self.0.lock().unwrap();
        (
            phase.into(),
            last.elapsed().as_secs(),
            env!("CARGO_PKG_VERSION").into(),
        )
    }
}

pub fn report() -> Result<bool> {
    let bus = backend::connect()?;
    let dbus = zbus::blocking::fdo::DBusProxy::new(&bus)?;
    if !dbus.name_has_owner(NAME.try_into()?)? {
        return Ok(false);
    }
    let reply = bus
        .call_method(Some(NAME), PATH, Some("org.cabcrs.Status"), "Report", &())
        .context("client busy or older daemon: finish sampling or restart the updated service")?;
    let (phase, age, version): (String, u64, String) = reply.body().deserialize()?;
    println!("daemon={version} state={phase} last_check={age}s");
    ensure!(
        phase == "running" && age < 150,
        "no recent successful cycle; check journalctl --user -u cabc-rs"
    );
    Ok(true)
}

// Signal progress from the main loop, never from the D-Bus worker threads.
pub fn watchdog() {
    use std::{
        env,
        os::{
            linux::net::SocketAddrExt,
            unix::{
                ffi::OsStrExt,
                net::{SocketAddr, UnixDatagram},
            },
        },
    };
    let Some(path) = env::var_os("NOTIFY_SOCKET") else {
        return;
    };
    let addr = match path.as_bytes().strip_prefix(b"@") {
        Some(name) => SocketAddr::from_abstract_name(name),
        None => SocketAddr::from_pathname(path),
    };
    if let (Ok(socket), Ok(addr)) = (UnixDatagram::unbound(), addr) {
        let _ = socket.set_write_timeout(Some(Duration::from_millis(200)));
        let _ = socket.send_to_addr(b"WATCHDOG=1", &addr);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires isolated session bus"]
    fn diagnostics_and_reconnect() -> Result<()> {
        let bus = backend::session()?;
        let health = Health::publish(&bus)?;
        health.update("running");
        assert!(report()?);
        assert!(backend::session().is_err());
        health.update("locked");
        assert!(report().is_err());
        bus.close()?;
        let deadline = Instant::now() + Duration::from_secs(2);
        while !matches!(report(), Ok(false)) {
            ensure!(Instant::now() < deadline, "closed client retained its name");
            std::thread::sleep(Duration::from_millis(10));
        }
        let next = backend::session()?;
        Health::publish(&next)?.update("running");
        assert!(report()?);
        Ok(())
    }
}
