//! Backend de pruebas: valores en memoria, sin tocar el sistema.
use crate::*;
use std::sync::Mutex;

pub struct Mock {
    pub audio: Mutex<AudioState>,
    pub backlight: Mutex<u32>,
    pub battery: Mutex<Option<Battery>>,
}
impl Default for Mock {
    fn default() -> Self {
        Mock { audio: Mutex::new(AudioState { volume: 50, muted: false }), backlight: Mutex::new(80), battery: Mutex::new(Some(Battery { percent: 90, charging: false })) }
    }
}
impl Audio for Mock {
    fn state(&self) -> Result<AudioState> {
        Ok(*self.audio.lock().unwrap())
    }
    fn set_volume(&self, percent: u32) -> Result<()> {
        let mut a = self.audio.lock().unwrap();
        a.volume = percent.min(100);
        a.muted = false;
        Ok(())
    }
    fn toggle_mute(&self) -> Result<()> {
        let mut a = self.audio.lock().unwrap();
        a.muted = !a.muted;
        Ok(())
    }
    fn watch(&self, f: &mut dyn FnMut(AudioState)) {
        f(*self.audio.lock().unwrap());
    }
}
impl Backlight for Mock {
    fn percent(&self) -> Result<u32> {
        Ok(*self.backlight.lock().unwrap())
    }
    fn set_percent(&self, percent: u32) -> Result<()> {
        *self.backlight.lock().unwrap() = percent.clamp(1, 100);
        Ok(())
    }
}
impl Power for Mock {
    fn battery(&self) -> Result<Battery> {
        self.battery.lock().unwrap().ok_or(Error::Unsupported)
    }
    fn reboot(&self) -> Result<()> {
        Ok(())
    }
    fn poweroff(&self) -> Result<()> {
        Ok(())
    }
}
impl Network for Mock {
    fn watch(&self, f: &mut dyn FnMut(NetState)) {
        f(NetState { kind: LinkKind::Ethernet, name: "mock".into() });
    }
    fn wifi_scan(&self) -> Result<Vec<WifiNetwork>> {
        Ok(vec![WifiNetwork { ssid: "casa".into(), signal: 80, secure: true, in_use: true, saved: true }])
    }
    fn wifi_connect(&self, _ssid: &str, _password: Option<&str>, _saved: bool) -> Result<()> {
        Ok(())
    }
}
impl Bluetooth for Mock {
    fn powered(&self) -> Result<bool> {
        Ok(true)
    }
    fn set_powered(&self, _on: bool) -> Result<()> {
        Ok(())
    }
    fn devices(&self) -> Result<Vec<BtDevice>> {
        Ok(vec![BtDevice { address: "00:11:22:33:44:55".into(), name: "auriculares".into(), connected: false }])
    }
    fn connect(&self, _a: &str) -> Result<()> {
        Ok(())
    }
    fn disconnect(&self, _a: &str) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volume_unmutes_and_clamps() {
        let m = Mock::default();
        m.toggle_mute().unwrap();
        m.set_volume(150).unwrap();
        assert_eq!(m.state().unwrap(), AudioState { volume: 100, muted: false });
    }
    #[test]
    fn backlight_never_zero() {
        let m = Mock::default();
        m.set_percent(0).unwrap();
        assert_eq!(m.percent().unwrap(), 1);
    }
}
