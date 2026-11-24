//! Ratón virtual para pruebas. Uso: dev-ptr [ancho alto] acciones…
//!   m X Y   mueve a (X, Y)      d / u   pulsa / suelta el botón izquierdo      r   clic derecho      s MS   espera
//! Ejemplo (arrastrar de (300,100) a (500,400)): dev-ptr 1280 720 m 300 100 d m 350 150 m 500 400 u
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_pointer::ButtonState, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::virtual_pointer::v1::client::{zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1};

struct St;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for St {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<wl_seat::WlSeat, ()> for St {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwlrVirtualPointerManagerV1, ()> for St {
    fn event(_: &mut Self, _: &ZwlrVirtualPointerManagerV1, _: <ZwlrVirtualPointerManagerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwlrVirtualPointerV1, ()> for St {
    fn event(_: &mut Self, _: &ZwlrVirtualPointerV1, _: <ZwlrVirtualPointerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (w, h, rest) = match (args.first().and_then(|a| a.parse::<u32>().ok()), args.get(1).and_then(|a| a.parse::<u32>().ok())) {
        (Some(w), Some(h)) => (w, h, &args[2..]),
        _ => (1280, 720, &args[..]),
    };
    let conn = Connection::connect_to_env().expect("sin Wayland");
    let (globals, mut queue) = registry_queue_init::<St>(&conn).expect("registro");
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ()).expect("sin seat");
    let mgr: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=2, ()).expect("el compositor no ofrece zwlr_virtual_pointer");
    let ptr = mgr.create_virtual_pointer(Some(&seat), &qh, ());
    let mut t: u32 = 1000;
    let mut st = St;
    let mut i = 0;
    while i < rest.len() {
        t += 20;
        match rest[i].as_str() {
            "m" => {
                let (x, y) = (rest[i + 1].parse::<u32>().unwrap(), rest[i + 2].parse::<u32>().unwrap());
                ptr.motion_absolute(t, x, y, w, h);
                ptr.frame();
                i += 3;
            }
            "d" => { ptr.button(t, 0x110, ButtonState::Pressed); ptr.frame(); i += 1; }
            "u" => { ptr.button(t, 0x110, ButtonState::Released); ptr.frame(); i += 1; }
            "r" => { ptr.button(t, 0x111, ButtonState::Pressed); ptr.frame(); ptr.button(t + 10, 0x111, ButtonState::Released); ptr.frame(); i += 1; }
            "s" => { let _ = queue.roundtrip(&mut st); std::thread::sleep(std::time::Duration::from_millis(rest[i + 1].parse().unwrap())); i += 2; }
            o => panic!("acción desconocida: {o}"),
        }
        let _ = queue.roundtrip(&mut st);
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let _ = queue.roundtrip(&mut st);
}
