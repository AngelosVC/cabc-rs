use anyhow::{Context, Result, bail, ensure};
use std::{env, process::Command, time::Duration};
use x11rb::{
    connection::Connection as _,
    protocol::{
        randr::ConnectionExt as _,
        xproto::{ConnectionExt, ImageFormat, ImageOrder},
    },
    rust_connection::RustConnection,
};
use zbus::blocking::{Connection, connection::Builder};

pub enum Source {
    Gnome,
    X11(Box<RustConnection>, usize),
    Grim,
}

pub fn connect() -> Result<Connection> {
    Ok(Builder::session()?
        .method_timeout(Duration::from_secs(5))
        .build()?)
}

pub fn session() -> Result<Connection> {
    let bus = connect()?;
    bus.request_name_with_flags(
        "org.cabcrs.Client",
        zbus::fdo::RequestNameFlags::DoNotQueue.into(),
    )
    .context("another cabc-rs client may be running")?;
    Ok(bus)
}

pub fn select<'a>(requested: &'a str, session: &str, desktop: &str) -> Result<&'a str> {
    match requested {
        "auto" if session == "x11" => Ok("x11"),
        "auto" if desktop.split(':').any(|s| s.eq_ignore_ascii_case("gnome")) => Ok("gnome"),
        "auto"
            if session == "wayland"
                && desktop
                    .split(':')
                    .any(|s| matches!(s.to_lowercase().as_str(), "sway" | "hyprland")) =>
        {
            Ok("grim")
        }
        "gnome" | "grim" => Ok(requested),
        "x11" if session == "x11" => Ok("x11"),
        _ => bail!(
            "unsupported backend {requested} / {desktop} / {session}; XWayland is not a desktop capture source"
        ),
    }
}

impl Source {
    pub fn open(requested: &str) -> Result<Self> {
        let session = env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let name = select(requested, &session, &desktop)?;
        eprintln!("backend={name}");
        Ok(match name {
            "gnome" => Self::Gnome,
            "grim" => Self::Grim,
            _ => {
                let (conn, index) = x11rb::connect(None)?;
                Self::X11(Box::new(conn), index)
            }
        })
    }

    pub fn sample(&self, bus: &Connection) -> Result<f64> {
        let luma = match self {
            Self::Gnome => bus
                .call_method(
                    Some("org.gnome.Shell"),
                    "/org/cabcrs/Luma",
                    Some("org.cabcrs.Luma"),
                    "Sample",
                    &(),
                )
                .context("check CABC Rust extension and unlock session")?
                .body()
                .deserialize::<f64>()?,
            Self::X11(conn, index) => x11(conn, *index)?,
            Self::Grim => {
                let out = Command::new("timeout")
                    .args(["-k", "1", "5", "grim", "-t", "ppm", "-s", "0.1", "-"])
                    .output()
                    .context("need coreutils timeout and grim")?;
                ensure!(
                    out.status.success(),
                    "grim failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
                ppm(&out.stdout)?
            }
        };
        ensure!((0.0..=255.).contains(&luma), "invalid luma");
        Ok(luma)
    }
}

fn rgb(r: u8, g: u8, b: u8) -> u64 {
    299 * r as u64 + 587 * g as u64 + 114 * b as u64
}

fn ppm(data: &[u8]) -> Result<f64> {
    let mut fields = data.splitn(5, u8::is_ascii_whitespace);
    ensure!(fields.next() == Some(&b"P6"[..]), "expected P6");
    let dimension = |v: Option<&[u8]>| -> Result<usize> {
        Ok(std::str::from_utf8(v.context("missing size")?)?.parse()?)
    };
    let w = dimension(fields.next())?;
    let h = dimension(fields.next())?;
    ensure!(fields.next() == Some(&b"255"[..]), "expected RGB8");
    let pixels = fields.next().context("missing pixels")?;
    ensure!(
        !pixels.is_empty() && w.checked_mul(h).and_then(|n| n.checked_mul(3)) == Some(pixels.len()),
        "bad dimensions"
    );
    let sum: u64 = pixels
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| rgb(p[0], p[1], p[2]))
        .sum();
    Ok(sum as f64 / (w * h) as f64 / 1000.)
}

fn x11(conn: &RustConnection, index: usize) -> Result<f64> {
    let setup = conn.setup();
    let screen = &setup.roots[index];
    let format = setup
        .pixmap_formats
        .iter()
        .find(|f| f.depth == screen.root_depth)
        .context("missing pixel format")?;
    let visual = screen
        .allowed_depths
        .iter()
        .flat_map(|d| &d.visuals)
        .find(|v| v.visual_id == screen.root_visual)
        .context("missing visual")?;
    ensure!(
        format.bits_per_pixel == 32
            && setup.image_byte_order == ImageOrder::LSB_FIRST
            && (visual.red_mask, visual.green_mask, visual.blue_mask) == (0xff0000, 0xff00, 0xff),
        "requires X11 BGRX"
    );
    let monitors = conn.randr_get_monitors(screen.root, true)?.reply()?;
    let m = monitors
        .monitors
        .iter()
        .find(|m| m.primary)
        .or_else(|| monitors.monitors.first())
        .context("no active monitor")?;
    let image = conn
        .get_image(
            ImageFormat::Z_PIXMAP,
            screen.root,
            m.x,
            m.y,
            m.width,
            m.height,
            u32::MAX,
        )?
        .reply()?;
    let w = m.width as usize;
    let h = m.height as usize;
    ensure!(
        w > 0 && h > 0 && w.checked_mul(h).and_then(|n| n.checked_mul(4)) == Some(image.data.len()),
        "bad X11 image"
    );
    let mut count = 0;
    let mut sum = 0;
    for row in image.data.chunks_exact(w * 4).step_by((h / 108).max(1)) {
        for p in row.as_chunks::<4>().0.iter().step_by((w / 192).max(1)) {
            sum += rgb(p[2], p[1], p[0]);
            count += 1;
        }
    }
    Ok(sum as f64 / count as f64 / 1000.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choose() {
        assert_eq!(select("auto", "wayland", "ubuntu:GNOME").unwrap(), "gnome");
        assert_eq!(select("auto", "x11", "XFCE").unwrap(), "x11");
        assert_eq!(select("auto", "wayland", "Hyprland").unwrap(), "grim");
        assert!(select("x11", "wayland", "KDE").is_err());
        assert!(select("auto", "wayland", "KDE").is_err());
    }
    #[test]
    fn ppm_values() {
        assert_eq!(ppm(b"P6\n2 1\n255\n\0\0\0\xff\xff\xff").unwrap(), 127.5);
        assert_eq!(ppm(b"P6\n1 1\n255\n\n\n\n").unwrap(), 10.);
        assert!(ppm(b"P6\n2 1\n255\n\0").is_err());
    }
}
