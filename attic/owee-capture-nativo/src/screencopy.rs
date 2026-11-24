//! Captura de pantalla nativa con `wlr-screencopy` (labwc/wlroots): sin portal, sin PipeWire y sin Qt.
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{
        wl_buffer::WlBuffer,
        wl_output::{self, WlOutput},
        wl_registry::WlRegistry,
        wl_shm::{self, WlShm},
        wl_shm_pool::WlShmPool,
    },
    Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self as fr, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

/// Una pantalla capturada, en píxeles físicos (formato BGRA de 32 bits tal como lo da el compositor).
pub struct Shot {
    pub width: i32,
    pub height: i32,
    pub stride: i32,
    /// true = con canal alfa (ARGB8888); false = sin él (XRGB8888)
    pub alpha: bool,
    pub y_invert: bool,
    pub data: Vec<u8>,
    pub output: String,
}

#[derive(Default)]
struct St {
    names: Vec<String>,
    fmt: Option<(wl_shm::Format, i32, i32, i32)>,
    y_invert: bool,
    ready: bool,
    failed: bool,
}

delegate_noop!(St: ignore WlShm);
delegate_noop!(St: ignore WlShmPool);
delegate_noop!(St: ignore WlBuffer);
delegate_noop!(St: ignore ZwlrScreencopyManagerV1);

impl Dispatch<WlRegistry, GlobalListContents> for St {
    fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as wayland_client::Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlOutput, usize> for St {
    fn event(st: &mut Self, _: &WlOutput, ev: wl_output::Event, idx: &usize, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = ev {
            if st.names.len() <= *idx {
                st.names.resize(*idx + 1, String::new());
            }
            st.names[*idx] = name;
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for St {
    fn event(st: &mut Self, _: &ZwlrScreencopyFrameV1, ev: fr::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            fr::Event::Buffer { format, width, height, stride } => {
                if let WEnum::Value(f) = format {
                    st.fmt = Some((f, width as i32, height as i32, stride as i32));
                } else {
                    st.failed = true;
                }
            }
            fr::Event::Flags { flags } => {
                st.y_invert = matches!(flags, WEnum::Value(f) if f.contains(fr::Flags::YInvert));
            }
            fr::Event::Ready { .. } => st.ready = true,
            fr::Event::Failed => st.failed = true,
            _ => {}
        }
    }
}

/// Captura la pantalla `output_name` (o la primera si es None).
pub fn capture(output_name: Option<&str>) -> Result<Shot, String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("sin Wayland: {e}"))?;
    let (globals, mut q) = registry_queue_init::<St>(&conn).map_err(|e| e.to_string())?;
    let qh = q.handle();
    let mut st = St::default();
    let shm: WlShm = globals.bind(&qh, 1..=1, ()).map_err(|_| "el compositor no ofrece wl_shm")?;
    let mgr: ZwlrScreencopyManagerV1 = globals.bind(&qh, 1..=1, ()).map_err(|_| "el compositor no ofrece wlr-screencopy (¿no es labwc/wlroots?)")?;

    let list: Vec<(u32, u32)> = globals.contents().with_list(|l| l.iter().filter(|g| g.interface == "wl_output").map(|g| (g.name, g.version)).collect());
    if list.is_empty() {
        return Err("no hay pantallas".into());
    }
    let outs: Vec<WlOutput> = list.iter().enumerate().map(|(i, (n, v))| globals.registry().bind::<WlOutput, _, _>(*n, (*v).min(4), &qh, i)).collect();
    q.roundtrip(&mut st).map_err(|e| e.to_string())?;
    let idx = output_name.and_then(|n| st.names.iter().position(|x| x == n)).unwrap_or(0);
    let output = st.names.get(idx).cloned().unwrap_or_default();

    let frame = mgr.capture_output(0, &outs[idx], &qh, ());
    while st.fmt.is_none() && !st.failed {
        q.blocking_dispatch(&mut st).map_err(|e| e.to_string())?;
    }
    let (format, w, h, stride) = st.fmt.ok_or("el compositor rechazó la captura")?;
    let alpha = match format {
        wl_shm::Format::Argb8888 => true,
        wl_shm::Format::Xrgb8888 => false,
        other => return Err(format!("formato de captura no soportado: {other:?}")),
    };

    // Memoria compartida para que el compositor copie la imagen.
    let size = (stride * h) as usize;
    let fd = unsafe {
        let raw = libc::memfd_create(c"owee-capture".as_ptr(), libc::MFD_CLOEXEC);
        if raw < 0 {
            return Err("memfd_create falló".into());
        }
        OwnedFd::from_raw_fd(raw)
    };
    if unsafe { libc::ftruncate(fd.as_raw_fd(), size as libc::off_t) } != 0 {
        return Err("ftruncate falló".into());
    }
    let map = unsafe { libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd.as_raw_fd(), 0) };
    if map == libc::MAP_FAILED {
        return Err("mmap falló".into());
    }
    let pool = shm.create_pool(fd.as_fd(), size as i32, &qh, ());
    let buf = pool.create_buffer(0, w, h, stride, format, &qh, ());
    frame.copy(&buf);
    while !st.ready && !st.failed {
        q.blocking_dispatch(&mut st).map_err(|e| e.to_string())?;
    }
    let result = if st.failed { Err("el compositor no pudo copiar la pantalla".to_string()) } else { Ok(unsafe { std::slice::from_raw_parts(map as *const u8, size) }.to_vec()) };
    unsafe { libc::munmap(map, size) };
    buf.destroy();
    pool.destroy();
    frame.destroy();
    Ok(Shot { width: w, height: h, stride, alpha, y_invert: st.y_invert, data: result?, output })
}

/// Nombres de las pantallas conectadas (para `wf-recorder -o`).
pub fn list_outputs() -> Vec<String> {
    let Ok(conn) = Connection::connect_to_env() else { return vec![] };
    let Ok((globals, mut q)) = registry_queue_init::<St>(&conn) else { return vec![] };
    let qh = q.handle();
    let mut st = St::default();
    let list: Vec<(u32, u32)> = globals.contents().with_list(|l| l.iter().filter(|g| g.interface == "wl_output").map(|g| (g.name, g.version)).collect());
    let _outs: Vec<WlOutput> = list.iter().enumerate().map(|(i, (n, v))| globals.registry().bind::<WlOutput, _, _>(*n, (*v).min(4), &qh, i)).collect();
    let _ = q.roundtrip(&mut st);
    st.names
}
