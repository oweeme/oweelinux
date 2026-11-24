//! Backend Linux: WirePlumber/PipeWire, sysfs, systemd y NetworkManager (D-Bus).
use crate::*;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Duration,
};
use zbus::{
    blocking::{fdo::PropertiesProxy, Connection, Proxy},
    zvariant::OwnedObjectPath,
};

pub struct Linux;

const SINK: &str = "@DEFAULT_AUDIO_SINK@";

impl Audio for Linux {
    fn state(&self) -> Result<AudioState> {
        let out = Command::new("wpctl").args(["get-volume", SINK]).output().map_err(|e| Error::Failed(e.to_string()))?;
        if !out.status.success() {
            return Err(Error::Failed("wpctl no responde".into()));
        }
        let t = String::from_utf8_lossy(&out.stdout);
        let v: f32 = t.split_whitespace().nth(1).and_then(|s| s.parse().ok()).ok_or_else(|| Error::Failed("volumen ilegible".into()))?;
        Ok(AudioState { volume: (v * 100.0).round() as u32, muted: t.contains("[MUTED]") })
    }
    fn set_volume(&self, percent: u32) -> Result<()> {
        if matches!(self.state(), Ok(AudioState { muted: true, .. })) {
            let _ = Command::new("wpctl").args(["set-mute", SINK, "0"]).status();
        }
        Command::new("wpctl").args(["set-volume", "-l", "1.0", SINK, &format!("{}%", percent.min(100))]).status().map(|_| ()).map_err(|e| Error::Failed(e.to_string()))
    }
    fn toggle_mute(&self) -> Result<()> {
        Command::new("wpctl").args(["set-mute", SINK, "toggle"]).status().map(|_| ()).map_err(|e| Error::Failed(e.to_string()))
    }
    fn watch(&self, f: &mut dyn FnMut(AudioState)) {
        loop {
            if let Ok(s) = self.state() {
                f(s);
            }
            if let Ok(mut child) = Command::new("pactl").arg("subscribe").stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
                if let Some(out) = child.stdout.take() {
                    // «Event 'change' on sink #N» (no las «sink-input» de cada app) y cambios de salida por defecto.
                    for l in BufReader::new(out).lines().map_while(std::result::Result::ok) {
                        if l.contains(" sink #") || l.contains(" server ") {
                            if let Ok(s) = self.state() {
                                f(s);
                            }
                        }
                    }
                }
                let _ = child.wait();
            }
            thread::sleep(Duration::from_secs(5));
        }
    }
}

fn bl_dir() -> Option<PathBuf> {
    let base = std::env::var("OWEE_BACKLIGHT_DIR").unwrap_or_else(|_| "/sys/class/backlight".into());
    fs::read_dir(base).ok()?.flatten().map(|e| e.path()).next()
}
fn num(p: PathBuf) -> Option<u64> {
    fs::read_to_string(p).ok()?.trim().parse().ok()
}

impl Backlight for Linux {
    fn percent(&self) -> Result<u32> {
        let d = bl_dir().ok_or(Error::Unsupported)?;
        let (cur, max) = (num(d.join("brightness")).ok_or(Error::Unsupported)?, num(d.join("max_brightness")).ok_or(Error::Unsupported)?.max(1));
        Ok((cur * 100 / max) as u32)
    }
    fn set_percent(&self, percent: u32) -> Result<()> {
        let d = bl_dir().ok_or(Error::Unsupported)?;
        let max = num(d.join("max_brightness")).ok_or_else(|| Error::Failed("no se pudo leer max_brightness".into()))?.max(1);
        // Nunca por debajo del 1 %: a 0 la pantalla puede quedar apagada del todo.
        let v = (max * percent.clamp(1, 100) as u64 / 100).max(1);
        fs::write(d.join("brightness"), v.to_string()).map_err(|e| Error::Failed(e.to_string()))
    }
}

impl Power for Linux {
    fn battery(&self) -> Result<Battery> {
        for entry in fs::read_dir("/sys/class/power_supply").map_err(|_| Error::Unsupported)?.flatten() {
            let p = entry.path();
            if fs::read_to_string(p.join("type")).map(|t| t.trim() != "Battery").unwrap_or(true) {
                continue;
            }
            let Some(percent) = fs::read_to_string(p.join("capacity")).ok().and_then(|s| s.trim().parse().ok()) else { continue };
            let charging = fs::read_to_string(p.join("status")).map(|s| s.trim() == "Charging").unwrap_or(false);
            return Ok(Battery { percent, charging });
        }
        Err(Error::Unsupported)
    }
    fn reboot(&self) -> Result<()> {
        Command::new("systemctl").arg("reboot").status().map(|_| ()).map_err(|e| Error::Failed(e.to_string()))
    }
    fn poweroff(&self) -> Result<()> {
        Command::new("systemctl").arg("poweroff").status().map(|_| ()).map_err(|e| Error::Failed(e.to_string()))
    }
}

const NM: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";

fn nm_state(conn: &Connection) -> zbus::Result<NetState> {
    let none = NetState { kind: LinkKind::None, name: String::new() };
    let nm = Proxy::new(conn, NM, NM_PATH, NM)?;
    let st: u32 = nm.get_property("State")?; // 70 = Internet; 60/50 = sin salida
    if st < 50 {
        return Ok(none);
    }
    let prim: OwnedObjectPath = nm.get_property("PrimaryConnection")?;
    if prim.as_str() == "/" {
        return Ok(none);
    }
    let ac = Proxy::new(conn, NM, prim.as_str(), "org.freedesktop.NetworkManager.Connection.Active")?;
    let ty: String = ac.get_property("Type")?;
    let name: String = ac.get_property("Id")?;
    let kind = match ty.as_str() {
        "802-11-wireless" => LinkKind::Wifi,
        "802-3-ethernet" => LinkKind::Ethernet,
        _ => LinkKind::Other,
    };
    Ok(NetState { kind, name })
}

fn nm_run(f: &mut dyn FnMut(NetState)) -> zbus::Result<()> {
    let conn = Connection::system()?;
    let props = PropertiesProxy::builder(&conn).destination(NM)?.path(NM_PATH)?.build()?;
    let changes = props.receive_properties_changed()?;
    f(nm_state(&conn)?);
    for _ in changes {
        f(nm_state(&conn)?);
    }
    Ok(())
}

/// `nmcli -t` separa con ':' y escapa los ':' de los valores como '\:'.
fn split(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut esc) = (vec![], String::new(), false);
    for c in line.chars() {
        match (esc, c) {
            (true, c) => {
                cur.push(c);
                esc = false;
            }
            (false, '\\') => esc = true,
            (false, ':') => out.push(std::mem::take(&mut cur)),
            (false, c) => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn nmcli(args: &[&str]) -> Option<String> {
    let o = Command::new("nmcli").args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

impl Network for Linux {
    fn watch(&self, f: &mut dyn FnMut(NetState)) {
        loop {
            let _ = nm_run(f);
            thread::sleep(Duration::from_secs(10));
        }
    }
    fn wifi_scan(&self) -> Result<Vec<WifiNetwork>> {
        let saved: std::collections::HashSet<String> = nmcli(&["-t", "-f", "NAME", "connection", "show"]).map(|t| t.lines().map(|l| split(l)[0].clone()).collect()).unwrap_or_default();
        let t = nmcli(&["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list"]).ok_or_else(|| Error::Failed("no hay WiFi o NetworkManager no responde".into()))?;
        let mut best: Vec<WifiNetwork> = vec![];
        for l in t.lines() {
            let f = split(l);
            if f.len() < 4 || f[1].is_empty() {
                continue;
            }
            let w = WifiNetwork { ssid: f[1].clone(), signal: f[2].parse().unwrap_or(0), secure: !f[3].is_empty() && f[3] != "--", in_use: f[0] == "*", saved: saved.contains(&f[1]) };
            match best.iter_mut().find(|b| b.ssid == w.ssid) {
                Some(b) if b.signal >= w.signal && !w.in_use => {}
                Some(b) => *b = w,
                None => best.push(w),
            }
        }
        best.sort_by(|a, b| b.in_use.cmp(&a.in_use).then(b.signal.cmp(&a.signal)));
        Ok(best)
    }
    fn wifi_connect(&self, ssid: &str, password: Option<&str>, saved: bool) -> Result<()> {
        let mut args: Vec<&str> = if saved { vec!["connection", "up", "id", ssid] } else { vec!["device", "wifi", "connect", ssid] };
        if let (false, Some(p)) = (saved, password) {
            args.extend(["password", p]);
        }
        let o = Command::new("nmcli").args(&args).output().map_err(|e| Error::Failed(e.to_string()))?;
        if o.status.success() {
            Ok(())
        } else {
            Err(Error::Failed(String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("No se pudo conectar").to_string()))
        }
    }
}

fn btctl(args: &[&str]) -> Result<String> {
    let o = Command::new("bluetoothctl").args(args).stdin(Stdio::null()).output().map_err(|_| Error::Unsupported)?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    } else {
        Err(Error::Failed(String::from_utf8_lossy(&o.stdout).lines().last().unwrap_or("bluetoothctl falló").to_string()))
    }
}

fn bt_list(filter: &str) -> Vec<(String, String)> {
    btctl(&["devices", filter])
        .map(|t| t.lines().filter_map(|l| l.strip_prefix("Device ")).filter_map(|r| r.split_once(' ')).map(|(a, n)| (a.to_string(), n.to_string())).collect())
        .unwrap_or_default()
}

impl Bluetooth for Linux {
    fn powered(&self) -> Result<bool> {
        if fs::read_dir("/sys/class/bluetooth").map(|mut d| d.next().is_none()).unwrap_or(true) {
            return Err(Error::Unsupported); // sin adaptador no se espera a bluetoothctl
        }
        Ok(btctl(&["show"])?.lines().any(|l| l.trim() == "Powered: yes"))
    }
    fn set_powered(&self, on: bool) -> Result<()> {
        btctl(&["power", if on { "on" } else { "off" }]).map(|_| ())
    }
    fn devices(&self) -> Result<Vec<BtDevice>> {
        let connected: Vec<String> = bt_list("Connected").into_iter().map(|d| d.0).collect();
        Ok(bt_list("Paired").into_iter().map(|(address, name)| BtDevice { connected: connected.contains(&address), address, name }).collect())
    }
    fn connect(&self, address: &str) -> Result<()> {
        btctl(&["connect", address]).map(|_| ())
    }
    fn disconnect(&self, address: &str) -> Result<()> {
        btctl(&["disconnect", address]).map(|_| ())
    }
}
