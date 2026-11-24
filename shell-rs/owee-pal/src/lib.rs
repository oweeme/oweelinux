//! owee-pal: capa de abstracción de plataforma (PAL).
//!
//! Regla de portabilidad: SOLO este crate usa `#[cfg(target_os)]`, órdenes del sistema (`wpctl`, `systemctl`...), `/sys`, `/proc`
//! o D-Bus. El resto del escritorio habla con estos traits y con tipos propios (nunca de systemd, udev, NetworkManager o D-Bus).
//! Hoy: backend `linux` (completo) y `mock` (pruebas sin hardware). FreeBSD (rc.d, devd, sysctl...) llegará más adelante.
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Unsupported,
    Failed(String),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Unsupported => write!(f, "no disponible en este sistema"),
            Error::Failed(s) => write!(f, "{s}"),
        }
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioState {
    pub volume: u32,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Battery {
    pub percent: u32,
    pub charging: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    None,
    Wifi,
    Ethernet,
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetState {
    pub kind: LinkKind,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u32,
    pub secure: bool,
    pub in_use: bool,
    /// Ya hay una conexión guardada con su contraseña.
    pub saved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BtDevice {
    pub address: String,
    pub name: String,
    pub connected: bool,
}

/// Volumen de la salida de audio por defecto.
pub trait Audio {
    fn state(&self) -> Result<AudioState>;
    /// Subir o bajar con el silencio puesto lo quita.
    fn set_volume(&self, percent: u32) -> Result<()>;
    fn toggle_mute(&self) -> Result<()>;
    /// Llama a `f` al empezar y cada vez que cambie algo; no vuelve (hilo propio de quien llama).
    fn watch(&self, f: &mut dyn FnMut(AudioState));
}

/// Retroiluminación de la pantalla.
pub trait Backlight {
    fn percent(&self) -> Result<u32>;
    fn set_percent(&self, percent: u32) -> Result<()>;
}

/// Batería y acciones de energía.
pub trait Power {
    fn battery(&self) -> Result<Battery>;
    fn reboot(&self) -> Result<()>;
    fn poweroff(&self) -> Result<()>;
}

/// Estado de la red (qué conexión sale a Internet).
pub trait Network {
    /// Llama a `f` al empezar y en cada cambio; si el gestor de red se cae, reintenta; no vuelve.
    fn watch(&self, f: &mut dyn FnMut(NetState));
    /// Redes Wi-Fi visibles (una por nombre, la mejor señal), la conectada primero.
    fn wifi_scan(&self) -> Result<Vec<WifiNetwork>>;
    /// Con `saved` se usa la conexión guardada; si no, `password` (None para redes abiertas).
    fn wifi_connect(&self, ssid: &str, password: Option<&str>, saved: bool) -> Result<()>;
}

/// Bluetooth: dispositivos ya emparejados.
pub trait Bluetooth {
    fn powered(&self) -> Result<bool>;
    fn set_powered(&self, on: bool) -> Result<()>;
    fn devices(&self) -> Result<Vec<BtDevice>>;
    fn connect(&self, address: &str) -> Result<()>;
    fn disconnect(&self, address: &str) -> Result<()>;
}

pub trait Platform: Audio + Backlight + Power + Network + Bluetooth + Send + Sync {}
impl<T: Audio + Backlight + Power + Network + Bluetooth + Send + Sync> Platform for T {}

#[cfg(target_os = "linux")]
pub mod linux;
pub mod mock;

/// El backend del sistema donde se compila.
#[cfg(target_os = "linux")]
pub fn system() -> linux::Linux {
    linux::Linux
}
#[cfg(not(target_os = "linux"))]
pub fn system() -> mock::Mock {
    mock::Mock::default()
}
