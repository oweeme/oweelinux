//! owee-capture: capturador de pantalla nativo de OweeLinux (Rust + GTK4 + wlr-screencopy).
//!   owee-capture                 selecciona una zona, anota y guarda/copia
//!   owee-capture --full          toda la pantalla, abre el editor
//!   owee-capture --now           toda la pantalla, guarda y copia sin abrir nada
//!   owee-capture --region X,Y,W,H   zona fija (en píxeles de la captura); sirve para scripts y pruebas
//!   owee-capture --present [stop|clear|zoom|draw|pass]   modo presentación: dibujar sobre la pantalla, láser y zoom
//!   owee-capture --record [--full] [--audio system|mic|none]   graba una zona (o toda la pantalla); la misma orden para parar
mod present;
mod rec;
mod screencopy;
mod ui;


fn main() -> gtk4::glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("uso: owee-capture [--full | --now | --region X,Y,W,H] [--output NOMBRE]\n     owee-capture --record [--full] [--audio system|mic|none]");
        return gtk4::glib::ExitCode::SUCCESS;
    }
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if args.iter().any(|a| a == "--present") {
        let mut a = vec!["owee-capture".to_string()];
        a.extend(args.iter().cloned());
        return present::run(a);
    }
    if args.iter().any(|a| a == "--record") {
        let audio = match opt("--audio").as_deref() {
            Some("none") => rec::Audio::None,
            Some("mic") => rec::Audio::Mic,
            _ => rec::Audio::System,
        };
        let code = rec::toggle(args.iter().any(|a| a == "--full"), audio);
        return if code == 0 { gtk4::glib::ExitCode::SUCCESS } else { gtk4::glib::ExitCode::FAILURE };
    }
    // La captura se hace ANTES de mostrar nada: así la imagen no incluye el selector.
    // Si hay una presentación en marcha, su barra se oculta un instante para que no salga en la imagen (los dibujos sí).
    present_bar(false);
    let shot = screencopy::capture(opt("--output").as_deref());
    present_bar(true);
    let shot = match shot {
        Ok(s) => s,
        Err(e) => {
            eprintln!("owee-capture: {e}");
            ui::notify("OweeLinux", &format!("No se pudo capturar la pantalla: {e}"));
            return gtk4::glib::ExitCode::FAILURE;
        }
    };
    let cfg = ui::Config {
        full: args.iter().any(|a| a == "--full"),
        now: args.iter().any(|a| a == "--now"),
        pick: args.iter().any(|a| a == "--pick"),
        region: opt("--region").and_then(|r| {
            let v: Vec<f64> = r.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            (v.len() == 4).then(|| (v[0], v[1], v[2], v[3]))
        }),
    };
    ui::run(shot, cfg)
}

/// Muestra u oculta la barra del modo presentación si hay uno en marcha (si no, no hace nada). Al ocultar se espera a que el compositor repinte.
pub fn present_bar(show: bool) {
    let ok = std::process::Command::new("owee-capture").args(["--present", if show { "showbar" } else { "hidebar" }]).status().map(|s| s.success()).unwrap_or(false);
    if ok && !show {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}
