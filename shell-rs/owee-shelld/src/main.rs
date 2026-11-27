//! owee-shelld: demonio del escritorio. Ventanas (Wayland), escritorios virtuales y órdenes por un socket Unix.
//! Siguiente: red/energía/volumen por D-Bus (zbus), bandeja.
mod audio;
mod brightness;
mod net;
mod wl;

use owee_ipc::{socket_path, Event, Request, Response, Window, TIMEOUT};
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    process::{Command, Stdio},
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

/// Estado compartido: el último evento de cada tipo (lo que recibe quien se suscribe) y los suscriptores.
pub struct Shared {
    state: Mutex<Vec<Event>>,
    subs: Mutex<Vec<UnixStream>>,
    /// Escritorio de cada ventana (id → escritorio).
    homes: Mutex<std::collections::HashMap<u32, u32>>,
}

/// Escritorios virtuales que declara labwc en su rc.xml (`<number>N</number>`); 4 si no se encuentra.
fn desktop_count() -> u32 {
    let home = std::env::var("HOME").unwrap_or_default();
    let cfg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    for p in [format!("{cfg}/labwc/rc.xml"), "/etc/xdg/labwc/rc.xml".to_string()] {
        if let Ok(t) = std::fs::read_to_string(p) {
            if let Some(i) = t.find("<number>") {
                let rest = &t[i + 8..];
                if let Some(n) = rest.split('<').next().and_then(|v| v.trim().parse::<u32>().ok()) {
                    return n.clamp(1, 9);
                }
            }
        }
    }
    4
}

fn line<T: serde::Serialize>(v: &T) -> String {
    let mut s = serde_json::to_string(v).unwrap();
    s.push('\n');
    s
}

impl Shared {
    /// Guarda el evento y avisa a los suscriptores, solo si cambió algo: sin cambios nadie despierta.
    pub fn publish(&self, ev: Event) {
        {
            let mut st = self.state.lock().unwrap();
            match st.iter_mut().find(|e| std::mem::discriminant(*e) == std::mem::discriminant(&ev)) {
                Some(slot) if *slot == ev => return,
                Some(slot) => *slot = ev.clone(),
                None => st.push(ev.clone()),
            }
        }
        let l = line(&ev);
        // Un suscriptor lento o muerto se descarta: nunca puede frenar al demonio.
        self.subs.lock().unwrap().retain_mut(|s| s.write_all(l.as_bytes()).is_ok());
    }
    pub fn set_windows(&self, mut windows: Vec<Window>) {
        let cur = self.desktops().0;
        {
            // Una ventana nueva nace en el escritorio actual; las que ya no existen se olvidan.
            let mut h = self.homes.lock().unwrap();
            h.retain(|id, _| windows.iter().any(|w| w.id == *id));
            for w in windows.iter_mut() {
                w.desktop = *h.entry(w.id).or_insert(cur);
            }
        }
        self.publish(Event::Windows { windows });
    }
    /// La ventana activa se va al escritorio `n` (y ese pasa a ser el actual, como hace labwc con SendToDesktop).
    fn move_active(&self, n: u32) {
        let mut ws = self.windows();
        if let Some(w) = ws.iter_mut().find(|w| w.active) {
            w.desktop = n;
            self.homes.lock().unwrap().insert(w.id, n);
        }
        self.publish(Event::Windows { windows: ws });
        self.set_desktop(n);
    }
    fn set_desktop(&self, current: u32) {
        self.publish(Event::Desktops { current, count: desktop_count() });
    }
    fn windows(&self) -> Vec<Window> {
        self.state.lock().unwrap().iter().find_map(|e| if let Event::Windows { windows } = e { Some(windows.clone()) } else { None }).unwrap_or_default()
    }
    fn desktops(&self) -> (u32, u32) {
        self.state.lock().unwrap().iter().find_map(|e| if let Event::Desktops { current, .. } = e { Some((*current, desktop_count())) } else { None }).unwrap_or((1, desktop_count()))
    }
}

/// «Pulsa» Super+Alt+F<N> con el teclado virtual: labwc no tiene otra orden externa para cambiar de escritorio.
fn goto_desktop(n: u32) {
    thread::spawn(move || {
        let f = format!("F{n}");
        let _ = Command::new("wtype")
            .args(["-M", "logo", "-M", "alt", "-k", &f, "-m", "alt", "-m", "logo"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

/// «Pulsa» Super+Mayús+N: rc.xml lo convierte en SendToDesktop N de la ventana activa.
fn send_active(n: u32) {
    thread::spawn(move || {
        let _ = Command::new("wtype").args(["-M", "logo", "-M", "shift", "-k", &n.to_string(), "-m", "shift", "-m", "logo"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    });
}

fn handle(mut s: UnixStream, started: Instant, sh: Arc<Shared>, tx: mpsc::Sender<wl::Cmd>, wake: Arc<UnixStream>) {
    s.set_read_timeout(Some(TIMEOUT)).ok();
    s.set_write_timeout(Some(Duration::from_millis(300))).ok();
    let mut text = String::new();
    // Como máximo una línea de 64 KiB: un cliente malo no puede hacer crecer la memoria.
    if BufReader::new((&s).take(65536)).read_line(&mut text).is_err() {
        return;
    }
    let ok = |data: serde_json::Value| Response::Ok { data };
    let resp = match serde_json::from_str::<Request>(&text) {
        Ok(Request::Ping) => ok("pong".into()),
        Ok(Request::Status) => ok(serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "uptime_s": started.elapsed().as_secs(),
            "windows": sh.windows().len(),
        })),
        Ok(Request::Windows) => ok(serde_json::to_value(sh.windows()).unwrap()),
        Ok(Request::Activate { id }) => {
            // activar una ventana de otro escritorio hace que labwc vaya a él; el demonio se entera aquí para que el panel y el Dock muestren el escritorio real
            if let Some(w) = sh.windows().into_iter().find(|w| w.id == id) {
                if w.desktop != 0 && w.desktop != sh.desktops().0 {
                    sh.set_desktop(w.desktop);
                }
            }
            let _ = tx.send(wl::Cmd::Activate(id));
            wl::wake_up(&wake);
            ok("enviado".into())
        }
        Ok(Request::Close { id }) => {
            let _ = tx.send(wl::Cmd::Close(id));
            wl::wake_up(&wake);
            ok("enviado".into())
        }
        Ok(Request::SendActive { n }) => {
            if (1..=desktop_count()).contains(&n) {
                send_active(n);
                ok("enviado".into())
            } else {
                Response::Err { error: format!("escritorio {n} fuera de rango") }
            }
        }
        Ok(Request::Desktops) => {
            let (current, count) = sh.desktops();
            ok(serde_json::json!({ "current": current, "count": count }))
        }
        Ok(Request::State) => ok(serde_json::to_value(&*sh.state.lock().unwrap()).unwrap()),
        // Tras cambiar, se vuelve a leer el valor real: no se depende de que lleguen los avisos de pactl
        // (y si el sistema no aceptó el cambio, la interfaz muestra lo que realmente hay).
        Ok(Request::SetVolume { percent }) => {
            audio::set_volume(percent);
            if let Some(e) = audio::read() {
                sh.publish(e);
            }
            ok("hecho".into())
        }
        Ok(Request::ToggleMute) => {
            audio::toggle_mute();
            if let Some(e) = audio::read() {
                sh.publish(e);
            }
            ok("hecho".into())
        }
        Ok(Request::SetRecording { active, since }) => {
            sh.publish(Event::Recording { active, since });
            ok("hecho".into())
        }
        Ok(Request::Refresh) => {
            for e in [audio::read(), brightness::read()].into_iter().flatten() {
                sh.publish(e);
            }
            ok("hecho".into())
        }
        Ok(Request::SetBrightness { percent }) => match brightness::set(percent) {
            Ok(()) => {
                if let Some(e) = brightness::read() {
                    sh.publish(e);
                }
                ok("hecho".into())
            }
            Err(error) => Response::Err { error },
        },
        Ok(Request::Goto { n }) => {
            let max = desktop_count();
            if (1..=max).contains(&n) {
                goto_desktop(n);
                ok("enviado".into())
            } else {
                Response::Err { error: format!("escritorio {n} fuera de 1..{max}") }
            }
        }
        Ok(Request::MoveActive { n }) => {
            sh.move_active(n);
            ok("movida".into())
        }
        Ok(Request::NoteDesktop { n }) => {
            sh.set_desktop(n);
            ok("anotado".into())
        }
        Ok(Request::Watch) => {
            // Se envía el estado actual y la conexión se queda abierta para los cambios.
            let first: String = sh.state.lock().unwrap().iter().map(line).collect();
            if s.write_all(first.as_bytes()).is_ok() {
                s.set_read_timeout(None).ok();
                if let Ok(c) = s.try_clone() {
                    sh.subs.lock().unwrap().push(c);
                }
            }
            return;
        }
        Err(e) => Response::Err { error: format!("petición no válida: {e}") },
    };
    let _ = s.write_all(line(&resp).as_bytes());
}

fn main() -> std::io::Result<()> {
    let path = socket_path();
    std::fs::create_dir_all(path.parent().unwrap())?;
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    let started = Instant::now();
    let shared = Arc::new(Shared { state: Mutex::new(vec![]), subs: Mutex::new(vec![]), homes: Mutex::new(Default::default()) });
    shared.set_desktop(1);
    shared.publish(Event::Windows { windows: vec![] });
    shared.publish(Event::Recording { active: false, since: 0 });
    if let Some(e) = brightness::read() {
        shared.publish(e);
    }
    audio::watch(shared.clone());
    net::watch(shared.clone());
    let (tx, rx) = mpsc::channel();
    let (wake_tx, wake_rx) = UnixStream::pair()?;
    let wake_tx = Arc::new(wake_tx);
    {
        let shared = shared.clone();
        // Si el compositor aún no está (o se reinicia), se reintenta cada 2 s; el resto del demonio sigue sirviendo.
        thread::spawn(move || {
            let mut wake_rx = wake_rx;
            let mut last = String::new();
            loop {
                if let Err(e) = wl::run(shared.clone(), &rx, &mut wake_rx) {
                    if e != last {
                        eprintln!("owee-shelld: ventanas no disponibles: {e}");
                        last = e;
                    }
                }
                shared.set_windows(vec![]);
                thread::sleep(Duration::from_secs(2));
            }
        });
    }
    eprintln!("owee-shelld escuchando en {}", path.display());
    for conn in listener.incoming().flatten() {
        let (sh, tx, wk) = (shared.clone(), tx.clone(), wake_tx.clone());
        thread::spawn(move || handle(conn, started, sh, tx, wk));
    }
    Ok(())
}
