//! Grabación de pantalla nativa: elige la zona (o toda la pantalla), lanza `wf-recorder` bajo un límite de memoria y lo vigila.
//! Es un interruptor: el mismo orden (`owee-capture --record`) que empieza, para. El panel muestra un indicador mientras graba.
//!
//! Por qué `systemd-run --scope` con tope de memoria: en una prueba real (HP, 15 GB) grabar con varias apps abiertas llenó la memoria y el equipo
//! se congeló y se reinició; el grabador no debe poder arrastrar al resto del sistema.
use crate::{screencopy, ui::notify};
use owee_ipc::{call, Request};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Audio {
    None,
    System,
    Mic,
}

fn run_dir() -> PathBuf {
    let d = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp")).join("owee");
    let _ = fs::create_dir_all(&d);
    d
}

fn state_file() -> PathBuf {
    run_dir().join("recording.json")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// ¿Sigue vivo ese proceso y es de verdad un grabador? (evita confundirlo con otro que reutilice el número)
fn is_recorder(pid: i32) -> bool {
    pid > 1 && fs::read_to_string(format!("/proc/{pid}/comm")).map(|c| c.trim() == "wf-recorder").unwrap_or(false)
}

fn read_state() -> Option<(i32, String)> {
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(state_file()).ok()?).ok()?;
    Some((v["pid"].as_i64()? as i32, v["path"].as_str()?.to_string()))
}

fn videos_dir() -> PathBuf {
    let base = gtk4::glib::user_special_dir(gtk4::glib::UserDirectory::Videos).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Videos"));
    base.join("Grabaciones")
}

fn tell_shell(active: bool, since: u64) {
    let _ = call(&Request::SetRecording { active, since });
}

fn which(cmd: &str) -> bool {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file())).unwrap_or(false)
}

/// Dispositivo de audio del sistema (lo que suena por los altavoces) = el «monitor» de la salida por defecto.
fn system_audio_device() -> Option<String> {
    let o = Command::new("pactl").arg("get-default-sink").output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (!s.is_empty()).then(|| format!("{s}.monitor"))
}

/// Pide al selector de zona (esta misma orden con --pick) la geometría; None = cancelado.
fn pick_region() -> Option<Option<String>> {
    let exe = std::env::current_exe().ok()?;
    let out = Command::new(exe).arg("--pick").stderr(Stdio::inherit()).output().ok()?;
    let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
    match t.as_str() {
        "" => None,
        "FULL" => Some(None),
        g => Some(Some(g.to_string())),
    }
}

/// Interruptor de grabación. Devuelve el código de salida del proceso.
pub fn toggle(full: bool, audio: Audio) -> i32 {
    if let Some((pid, _)) = read_state() {
        if is_recorder(pid) {
            unsafe { libc::kill(pid, libc::SIGINT) }; // wf-recorder cierra bien el archivo con SIGINT
            return 0;
        }
        let _ = fs::remove_file(state_file()); // restos de una grabación que murió sin avisar
    }
    if !which("wf-recorder") {
        notify("Grabación", "Falta wf-recorder en este sistema.");
        return 1;
    }
    let region = if full {
        None
    } else {
        match pick_region() {
            Some(r) => r,
            None => return 0, // cancelado
        }
    };
    let dir = videos_dir();
    if fs::create_dir_all(&dir).is_err() {
        notify("Grabación", "No se pudo crear la carpeta de grabaciones.");
        return 1;
    }
    let stamp = gtk4::glib::DateTime::now_local().ok().and_then(|d| d.format("%Y%m%d-%H%M%S").ok()).map(|s| s.to_string()).unwrap_or_else(|| now().to_string());
    let file = dir.join(format!("grabacion-{stamp}.mp4"));

    let mut rec: Vec<String> = vec!["wf-recorder".into(), "-f".into(), file.display().to_string(), "-c".into(), "libx264".into(), "-x".into(), "yuv420p".into(), "-p".into(), "preset=veryfast".into(), "-p".into(), "crf=26".into()];
    match &region {
        Some(g) => rec.extend(["-g".into(), g.clone()]),
        None => {
            if let Some(o) = screencopy::list_outputs().into_iter().find(|o| !o.is_empty()) {
                rec.extend(["-o".into(), o]);
            }
        }
    }
    match audio {
        Audio::System => {
            if let Some(d) = system_audio_device() {
                rec.push(format!("--audio={d}"));
            }
        }
        Audio::Mic => rec.push("--audio".into()),
        Audio::None => {}
    }

    let log = run_dir().join("recorder.log");
    let spawn = |scoped: bool| {
        let mut argv: Vec<String> = vec![];
        if scoped {
            argv.extend(["systemd-run", "--user", "--scope", "--quiet", "-p", "MemoryMax=40%", "-p", "MemorySwapMax=0"].map(String::from));
        }
        argv.extend(rec.iter().cloned());
        let f = fs::File::create(&log).ok()?;
        Command::new(&argv[0]).args(&argv[1..]).stdout(Stdio::null()).stderr(f).spawn().ok()
    };
    // Con tope de memoria si hay systemd de usuario; si no arranca (sin bus de usuario), sin tope antes que sin grabar.
    let mut child = match spawn(which("systemd-run")) {
        Some(c) => c,
        None => match spawn(false) {
            Some(c) => c,
            None => {
                notify("Grabación", "No se pudo iniciar wf-recorder.");
                return 1;
            }
        },
    };
    std::thread::sleep(Duration::from_millis(1200));
    if let Ok(Some(st)) = child.try_wait() {
        if !st.success() && which("systemd-run") {
            // systemd-run falló al crear el ámbito: reintento directo
            if let Some(c) = spawn(false) {
                child = c;
            }
        }
    }
    let since = now();
    let _ = fs::write(state_file(), serde_json::json!({ "pid": child.id(), "path": file.display().to_string(), "since": since }).to_string());
    tell_shell(true, since);
    notify("Grabando la pantalla", "Pulsa el mismo atajo o el botón rojo del panel para parar.");

    let status = child.wait();
    let _ = fs::remove_file(state_file());
    tell_shell(false, 0);
    let size = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    if size > 1000 {
        notify("Grabación guardada", &file.display().to_string());
        0
    } else {
        let why = fs::read_to_string(&log).ok().and_then(|t| t.lines().last().map(|l| l.to_string())).unwrap_or_default();
        notify("La grabación falló", &format!("{} {}", status.map(|s| s.to_string()).unwrap_or_default(), why));
        let _ = fs::remove_file(&file);
        1
    }
}
