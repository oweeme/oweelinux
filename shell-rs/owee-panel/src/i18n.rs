//! Idioma del panel: mismo mecanismo que Python (`_("texto en español")`): el idioma sale de ~/.config/owee/settings.json (clave «lang») o de LANG,
//! y cada idioma tiene un catálogo {"español": "traducción"} en /usr/share/owee/i18n/<código>.json. Si falta una cadena se muestra en español.
//! Marcadores `{0}`, `{1}`…: `tr_args("Conectando a {0}…", &[ssid])`.
use std::collections::HashMap;
use std::sync::OnceLock;

pub fn code() -> String {
    let cfg = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    if let Some(l) = std::fs::read_to_string(cfg.join("owee").join("settings.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|j| j.get("lang").and_then(|v| v.as_str().map(String::from))) {
        if !l.is_empty() {
            return l;
        }
    }
    let env = std::env::var("LANGUAGE").or_else(|_| std::env::var("LANG")).unwrap_or_default();
    let first = env.split(':').next().unwrap_or("").split('.').next().unwrap_or("").to_string();
    if first.starts_with("qow") {
        return if std::env::var("LANG").unwrap_or_default().contains("@owee") { "qow@owee".into() } else { "qow".into() };
    }
    first.split('_').next().unwrap_or("es").to_string()
}

fn catalog() -> &'static HashMap<String, String> {
    static C: OnceLock<HashMap<String, String>> = OnceLock::new();
    C.get_or_init(|| {
        let c = code();
        if c.is_empty() || c == "es" || !c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '@' || ch == '-') {
            return HashMap::new();
        }
        std::fs::read_to_string(format!("/usr/share/owee/i18n/{c}.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    })
}

pub fn tr(s: &str) -> String {
    catalog().get(s).filter(|v| !v.is_empty()).cloned().unwrap_or_else(|| s.to_string())
}

pub fn tr_args(s: &str, args: &[&str]) -> String {
    let mut out = tr(s);
    for (i, a) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), a);
    }
    out
}

/// Idioma con que arrancó el panel: si Ajustes lo cambia, el panel se reinicia solo (ver corners.rs).
static INITIAL: OnceLock<String> = OnceLock::new();

pub fn changed() -> bool {
    INITIAL.get().map(|c| *c != code()).unwrap_or(false)
}

/// Locale del sistema de cada idioma (misma tabla que owee_i18n.LANGS).
fn locale_of(code: &str) -> Option<&'static str> {
    Some(match code {
        "es" => "es_ES.UTF-8", "en" => "en_US.UTF-8", "pt" => "pt_BR.UTF-8", "fr" => "fr_FR.UTF-8", "de" => "de_DE.UTF-8", "it" => "it_IT.UTF-8",
        "ru" => "ru_RU.UTF-8", "uk" => "uk_UA.UTF-8", "zh" => "zh_CN.UTF-8", "ja" => "ja_JP.UTF-8", "ko" => "ko_KR.UTF-8", "ar" => "ar_SA.UTF-8",
        "fa" => "fa_IR.UTF-8", "hi" => "hi_IN.UTF-8", "ur" => "ur_PK.UTF-8", "id" => "id_ID.UTF-8", "ms" => "ms_MY.UTF-8", "pl" => "pl_PL.UTF-8",
        "fi" => "fi_FI.UTF-8", "sv" => "sv_SE.UTF-8", "qow" | "qow@owee" => "qow_BO.UTF-8",
        _ => return None,
    })
}

extern "C" {
    fn setlocale(category: i32, locale: *const std::os::raw::c_char) -> *const std::os::raw::c_char;
}

/// Pone el idioma elegido en Ajustes como locale del proceso ANTES de iniciar GTK: así la hora, el calendario y los botones estándar salen en ese idioma.
/// Si ese locale no existe en el sistema, se deja el que había.
pub fn apply_locale() {
    let c = code();
    let _ = INITIAL.set(c.clone());
    let Some(loc) = locale_of(&c) else { return };
    for cand in [loc.to_string(), loc.replace("UTF-8", "utf8")] {
        let Ok(cs) = std::ffi::CString::new(cand.clone()) else { continue };
        if unsafe { setlocale(6, cs.as_ptr()) }.is_null() {
            continue;
        }
        std::env::set_var("LC_ALL", &cand);
        std::env::set_var("LANG", &cand);
        std::env::set_var("LANGUAGE", cand.split('.').next().unwrap_or(&cand));
        // las apps que arrancan por D-Bus (Archivos, la tienda) toman el idioma del entorno de activación de D-Bus
        let _ = std::process::Command::new("dbus-update-activation-environment").args(["--systemd", "LANG", "LANGUAGE", "LC_ALL"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
        return;
    }
}
