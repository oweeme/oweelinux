//! Lado Wayland del demonio: ventanas abiertas con `wlr-foreign-toplevel-management` (lo que usa labwc).
//! Un hilo propio con su bucle de eventos; el resto del programa solo ve la lista compartida y envía órdenes por un canal.
use crate::Shared;
use owee_ipc::Window;
use std::{
    io::{Read, Write},
    os::fd::AsRawFd,
    sync::{mpsc::Receiver, Arc},
};
use wayland_client::{
    backend::WaylandError,
    event_created_child,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_registry::WlRegistry, wl_seat::WlSeat},
    Connection, Dispatch, Proxy, QueueHandle,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self as hnd, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self as mgr, ZwlrForeignToplevelManagerV1},
};

pub enum Cmd {
    Activate(u32),
    Close(u32),
}

struct Win {
    handle: ZwlrForeignToplevelHandleV1,
    info: Window,
}

struct State {
    wins: Vec<Win>,
    seat: Option<WlSeat>,
    shared: Arc<Shared>,
}

impl State {
    /// Publica la lista (solo ventanas ya completas) y avisa a los suscriptores.
    fn publish(&self) {
        let list: Vec<Window> = self.wins.iter().filter(|w| !w.info.title.is_empty() || !w.info.app_id.is_empty()).map(|w| w.info.clone()).collect();
        self.shared.set_windows(list);
    }
}

pub fn run(shared: Arc<Shared>, rx: &Receiver<Cmd>, wake: &mut std::os::unix::net::UnixStream) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("sin Wayland: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let _mgr: ZwlrForeignToplevelManagerV1 = globals
        .bind(&qh, 1..=3, ())
        .map_err(|_| "el compositor no ofrece wlr-foreign-toplevel-management".to_string())?;
    let seat: Option<WlSeat> = globals.bind(&qh, 1..=1, ()).ok();
    let mut st = State { wins: vec![], seat, shared };
    st.publish();
    wake.set_nonblocking(true).ok();

    loop {
        queue.dispatch_pending(&mut st).map_err(|e| e.to_string())?;
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Cmd::Activate(id) => {
                    if let (Some(w), Some(seat)) = (st.wins.iter().find(|w| w.info.id == id), &st.seat) {
                        if w.info.minimized {
                            w.handle.unset_minimized();
                        }
                        w.handle.activate(seat);
                    }
                }
                Cmd::Close(id) => {
                    if let Some(w) = st.wins.iter().find(|w| w.info.id == id) {
                        w.handle.close();
                    }
                }
            }
        }
        conn.flush().map_err(|e| e.to_string())?;
        let Some(guard) = queue.prepare_read() else { continue };
        let mut fds = [
            libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: wake.as_raw_fd(), events: libc::POLLIN, revents: 0 },
        ];
        // Sin tiempo límite: duerme hasta que haya algo del compositor o una orden (cero consumo en reposo).
        unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) };
        if fds[0].revents & libc::POLLIN != 0 {
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.to_string()),
            }
        } else {
            drop(guard);
        }
        if fds[1].revents & libc::POLLIN != 0 {
            let mut buf = [0u8; 64];
            while wake.read(&mut buf).map(|n| n > 0).unwrap_or(false) {}
        }
    }
}

/// Despierta el bucle de Wayland desde otro hilo.
pub fn wake_up(tx: &std::os::unix::net::UnixStream) {
    let _ = (&*tx).write_all(&[1]);
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlSeat, ()> for State {
    fn event(_: &mut Self, _: &WlSeat, _: <WlSeat as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(st: &mut Self, _: &ZwlrForeignToplevelManagerV1, ev: mgr::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let mgr::Event::Toplevel { toplevel } = ev {
            let id = toplevel.id().protocol_id();
            st.wins.push(Win { handle: toplevel, info: Window { id, ..Default::default() } });
        }
    }
    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        mgr::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(st: &mut Self, h: &ZwlrForeignToplevelHandleV1, ev: hnd::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let Some(i) = st.wins.iter().position(|w| &w.handle == h) else { return };
        match ev {
            hnd::Event::Title { title } => st.wins[i].info.title = title,
            hnd::Event::AppId { app_id } => st.wins[i].info.app_id = app_id,
            hnd::Event::State { state } => {
                let flags: Vec<u32> = state.chunks_exact(4).map(|c| u32::from_ne_bytes([c[0], c[1], c[2], c[3]])).collect();
                let w = &mut st.wins[i].info;
                w.maximized = flags.contains(&(hnd::State::Maximized as u32));
                w.minimized = flags.contains(&(hnd::State::Minimized as u32));
                w.active = flags.contains(&(hnd::State::Activated as u32));
            }
            hnd::Event::Done => st.publish(),
            hnd::Event::Closed => {
                st.wins.remove(i);
                h.destroy();
                st.publish();
            }
            _ => {}
        }
    }
}
