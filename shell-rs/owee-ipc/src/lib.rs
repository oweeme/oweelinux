//! Protocolo entre `owee-shelld` (demonio) y sus clientes (CLI, panel...).
//! Una petición por línea, en JSON; una respuesta por línea. Se puede probar con `nc -U`.
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    time::Duration,
};

/// Tiempo máximo que un cliente espera al demonio: ningún componente se queda colgado esperando a otro.
pub const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Window {
    pub id: u32,
    pub title: String,
    pub app_id: String,
    pub active: bool,
    pub minimized: bool,
    pub maximized: bool,
    /// Escritorio donde está la ventana (labwc no lo informa: el demonio anota el escritorio en que se abrió y los cambios por atajo). 0 = desconocido.
    #[serde(default)]
    pub desktop: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    Ping,
    Status,
    /// Lista de ventanas abiertas.
    Windows,
    /// Trae la ventana al frente (la desminimiza si hace falta).
    Activate { id: u32 },
    Close { id: u32 },
    /// Suscripción: el demonio envía un `Event` cada vez que algo cambia (y el estado actual al empezar).
    Watch,
    /// Escritorios virtuales: cuántos hay y cuál es el actual.
    Desktops,
    /// Ir al escritorio N (el demonio «pulsa» el atajo Super+Alt+F<N> de labwc).
    Goto { n: u32 },
    /// Lo llaman los atajos de rc.xml (`owee-desktop`) para anotar el escritorio actual.
    NoteDesktop { n: u32 },
    /// La ventana activa pasa al escritorio N (lo llaman los atajos Super+Mayús+N de rc.xml).
    MoveActive { n: u32 },
    /// Envía la ventana activa al escritorio N «pulsando» Super+Mayús+N (rc.xml hace SendToDesktop y anota el cambio). Lo usa el panel para traer aquí una app de ventana única.
    SendActive { n: u32 },
    /// Todo el estado actual (ventanas, escritorios, volumen, brillo, red) como lista de eventos.
    State,
    SetVolume { percent: u32 },
    ToggleMute,
    SetBrightness { percent: u32 },
    /// Vuelve a leer volumen y brillo del sistema y publica lo que haya cambiado.
    Refresh,
    /// Lo llama owee-capture al empezar y al terminar una grabación (el panel muestra el indicador).
    SetRecording { active: bool, since: u64 },
}

/// Lo que recibe un suscriptor (`Watch`), una línea JSON por evento.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Windows { windows: Vec<Window> },
    Desktops { current: u32, count: u32 },
    /// Salida de audio por defecto. No se emite si no hay WirePlumber.
    Audio { volume: u32, muted: bool },
    /// Brillo de la pantalla (solo si hay retroiluminación, p. ej. en portátiles).
    Brightness { percent: u32 },
    /// Conexión principal: `kind` = wifi | ethernet | other | none.
    Network { kind: String, name: String },
    /// Grabación de pantalla en curso (`since` = instante de inicio, segundos Unix).
    Recording { active: bool, since: u64 },
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "ok", rename_all = "snake_case")]
pub enum Response {
    #[serde(rename = "true")]
    Ok { data: serde_json::Value },
    #[serde(rename = "false")]
    Err { error: String },
}

pub fn socket_path() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("owee").join("shell.sock")
}

fn connect(timeouts: bool) -> Result<UnixStream, String> {
    let s = UnixStream::connect(socket_path()).map_err(|e| format!("owee-shelld no responde: {e}"))?;
    if timeouts {
        s.set_read_timeout(Some(TIMEOUT)).ok();
    }
    s.set_write_timeout(Some(TIMEOUT)).ok();
    Ok(s)
}

fn send(s: &mut UnixStream, req: &Request) -> Result<(), String> {
    let mut line = serde_json::to_string(req).map_err(|e| e.to_string())?;
    line.push('\n');
    s.write_all(line.as_bytes()).map_err(|e| e.to_string())
}

/// Envía una petición y devuelve la respuesta, con tiempo límite en conexión, escritura y lectura.
pub fn call(req: &Request) -> Result<Response, String> {
    let mut s = connect(true)?;
    send(&mut s, req)?;
    let mut out = String::new();
    BufReader::new(s).read_line(&mut out).map_err(|e| e.to_string())?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

pub fn windows() -> Result<Vec<Window>, String> {
    match call(&Request::Windows)? {
        Response::Ok { data } => serde_json::from_value(data).map_err(|e| e.to_string()),
        Response::Err { error } => Err(error),
    }
}

/// Suscripción a los eventos del escritorio (ventanas, escritorios). Bloquea esperando cambios: llámala desde un hilo propio, nunca desde la interfaz.
/// Devuelve cuando el demonio cierra la conexión.
pub fn watch(mut on_event: impl FnMut(Event)) -> Result<(), String> {
    let mut s = connect(false)?;
    send(&mut s, &Request::Watch)?;
    for line in BufReader::new(s).lines() {
        let line = line.map_err(|e| e.to_string())?;
        if let Ok(ev) = serde_json::from_str::<Event>(&line) {
            on_event(ev);
        }
    }
    Ok(())
}
