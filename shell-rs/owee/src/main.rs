//! `owee`: la línea de órdenes del escritorio (como swaymsg/i3-msg). Todo lo que hace la interfaz se puede hacer aquí.
use owee_ipc::{call, windows, Request, Response};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let id = |i: usize| -> u32 {
        a.get(i).and_then(|s| s.parse().ok()).unwrap_or_else(|| {
            eprintln!("falta el id de la ventana (mira `owee windows`)");
            std::process::exit(2)
        })
    };
    let req = match a.first().map(String::as_str) {
        Some("ping") => Request::Ping,
        Some("status") => Request::Status,
        Some("windows") => {
            match windows() {
                Ok(ws) if a.get(1).map(String::as_str) == Some("--json") => println!("{}", serde_json::to_string(&ws).unwrap()),
                Ok(ws) => {
                    for w in ws {
                        let f = format!("{}{}{}", if w.active { "*" } else { "" }, if w.minimized { "m" } else { "" }, if w.maximized { "M" } else { "" });
                        println!("{:>4} {:<3} {:<24} {}", w.id, f, w.app_id, w.title);
                    }
                }
                Err(e) => fail(&e),
            }
            return;
        }
        Some("activate") => Request::Activate { id: id(1) },
        Some("close") => Request::Close { id: id(1) },
        Some("desktops") => Request::Desktops,
        Some("state") => Request::State,
        Some("volume") => Request::SetVolume { percent: id(1) },
        Some("mute") => Request::ToggleMute,
        Some("refresh") => Request::Refresh,
        Some("brightness") => Request::SetBrightness { percent: id(1) },
        Some("desktop") => Request::Goto { n: id(1) },
        Some("note-desktop") => Request::NoteDesktop { n: id(1) },
        Some("move-active") => Request::MoveActive { n: id(1) },
        _ => {
            eprintln!("uso: owee <ping|status|windows [--json]|activate ID|close ID|desktops|desktop N|state|volume N|mute|brightness N>");
            std::process::exit(2);
        }
    };
    match call(&req) {
        Ok(Response::Ok { data }) => println!("{data}"),
        Ok(Response::Err { error }) | Err(error) => fail(&error),
    }
}

fn fail(e: &str) -> ! {
    eprintln!("error: {e}");
    std::process::exit(1)
}
