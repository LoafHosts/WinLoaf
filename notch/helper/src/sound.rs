//! The volume keys and the beat of the music.
//!
//! The keys: SteelSeries Sonar keeps Windows' own volume at 100 and has another one, so
//! with it the keys do nothing. Here they move whichever of the two can be heard.

use crate::{send, tell};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ,
};
use windows::core::{HSTRING, Interface, Result, w};

/// Percent for one press, the same as Windows.
const STEP: f64 = 2.0;

/// One of the volume keys: 0 mutes, 1 is quieter, 2 is louder.
pub fn press(key: usize) {
    let volume = match Sonar::find() {
        Some(sonar) => sonar.level().and_then(|(level, muted)| match key {
            0 => sonar.mute(!muted),
            1 => sonar.set(level - STEP),
            _ => sonar.set(level + STEP),
        }),
        None => {
            let _ = step(key);
            None
        }
    };
    tell(&json!({ "up": true, "volume": volume.map(say), "key": true }));
}

fn say((level, muted): (f64, bool)) -> Value {
    json!({ "level": level, "muted": muted })
}

/// Sonar's volume, or nothing while Windows' own is the one that counts.
pub fn level() -> Option<Value> {
    Sonar::find()?.level().map(say)
}

/// Moves Sonar's volume to `level` or changes `muted`, and says how loud it is then.
pub fn change(wish: &Value) -> Option<Value> {
    let sonar = Sonar::find()?;
    let new = match (wish["level"].as_f64(), wish["muted"].as_bool()) {
        (Some(level), _) => sonar.set(level),
        (_, Some(muted)) => sonar.mute(muted),
        _ => sonar.level(),
    };
    new.map(say)
}

// ---- Windows' own volume ----

fn devices() -> Result<IMMDeviceEnumerator> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

fn speakers() -> Result<IMMDevice> {
    unsafe { devices()?.GetDefaultAudioEndpoint(eRender, eMultimedia) }
}

fn step(key: usize) -> Result<()> {
    let none = std::ptr::null();
    unsafe {
        let volume: IAudioEndpointVolume = speakers()?.Activate(CLSCTX_ALL, None)?;
        match key {
            0 => volume.SetMute(!volume.GetMute()?.as_bool(), none),
            1 => volume.VolumeStepDown(none),
            _ => volume.VolumeStepUp(none),
        }
    }
}

// ---- The beat ----

/// The program that plays, as Windows names it, and whether somebody listens to it already.
static BEAT: Mutex<(String, bool)> = Mutex::new((String::new(), false));

/// Follows how loud a program is. `session` is any of its volumes. Without one it stops.
pub fn follow(wish: &Value) -> Value {
    let session = wish["session"].as_str().unwrap_or_default();
    let mut beat = BEAT.lock().unwrap();
    beat.0 = program(session).to_owned();
    if !beat.0.is_empty() && !beat.1 {
        beat.1 = true;
        std::thread::spawn(listen);
    }
    Value::Null
}

/// `{device}|\Device\HarddiskVolume3\App\app.exe%b{...}|1%b42` is about `\Device\...\app.exe`.
fn program(session: &str) -> &str {
    let rest = session.split('|').nth(1).unwrap_or_default();
    rest.split("%b").next().unwrap_or_default()
}

/// Only reads the loudness Windows measures anyway. The sound itself stays where it is.
fn listen() {
    let mut meters = Vec::new();
    let (mut loudest, mut last) = (0.0_f32, 0.0);
    for round in 0_u32.. {
        let name = {
            let mut beat = BEAT.lock().unwrap();
            if beat.0.is_empty() {
                beat.1 = false;
                break;
            }
            beat.0.clone()
        };
        // Volumes come and go with every song in some programs.
        if round % 32 == 0 {
            meters = meters_of(&name).unwrap_or_default();
        }
        let peaks = meters
            .iter()
            .map(|m| unsafe { m.GetPeakValue() }.unwrap_or(0.0));
        let peak = peaks.fold(0.0, f32::max);
        // A quiet song should dance as well as a loud one.
        loudest = peak.max(loudest * 0.997);
        let beat = if loudest > 0.001 {
            (peak / loudest * 100.0).round()
        } else {
            0.0
        };
        if beat != last {
            send(&format!("event: beat\ndata: {}\n\n", beat / 100.0));
            last = beat;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    send("event: beat\ndata: 0\n\n");
}

fn meters_of(name: &str) -> Result<Vec<IAudioMeterInformation>> {
    let mut found = Vec::new();
    unsafe {
        let all = devices()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..all.GetCount()? {
            let Ok(manager) = all
                .Item(i)?
                .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
            else {
                continue;
            };
            let sessions = manager.GetSessionEnumerator()?;
            for j in 0..sessions.GetCount()? {
                let session: IAudioSessionControl2 = sessions.GetSession(j)?.cast()?;
                let id = session.GetSessionIdentifier()?;
                let same = id.to_string().is_ok_and(|id| program(&id) == name);
                CoTaskMemFree(Some(id.0.cast()));
                if same {
                    found.push(session.cast()?);
                }
            }
        }
    }
    Ok(found)
}

// ---- SteelSeries Sonar ----

/// Where Sonar answers. It is another port after every start.
static PORT: Mutex<Option<u16>> = Mutex::new(None);

struct Sonar {
    port: u16,
    /// Two mixes, one to hear and one to stream. The keys belong to the one to hear.
    streamer: bool,
}

impl Sonar {
    /// Only while it is what Windows plays through.
    fn find() -> Option<Self> {
        let name = unsafe {
            let store = speakers().ok()?.OpenPropertyStore(STGM_READ).ok()?;
            store.GetValue(&PKEY_Device_FriendlyName).ok()?.to_string()
        };
        if !name.contains("SteelSeries Sonar") {
            return None;
        }
        let known = *PORT.lock().unwrap();
        let ask = |port| Some((port, http("GET", port, "/mode/", false)?));
        let (port, mode) = known.and_then(ask).or_else(|| ask(Self::port()?))?;
        *PORT.lock().unwrap() = Some(port);
        let streamer = mode.contains("stream");
        Some(Self { port, streamer })
    }

    /// SteelSeries' main program knows the port, and says itself where it can be asked.
    fn port() -> Option<u16> {
        let folder = std::env::var_os("ProgramData")?;
        let file = std::path::Path::new(&folder).join("SteelSeries/GG/coreProps.json");
        let main: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        let apps = http(
            "GET",
            port_of(&main["ggEncryptedAddress"])?,
            "/subApps",
            true,
        )?;
        let apps: Value = serde_json::from_str(&apps).ok()?;
        port_of(&apps["subApps"]["sonar"]["metadata"]["webServerAddress"])
    }

    fn level(&self) -> Option<(f64, bool)> {
        let mix = if self.streamer { "streamer" } else { "classic" };
        self.read(&http(
            "GET",
            self.port,
            &format!("/volumeSettings/{mix}"),
            false,
        )?)
    }

    fn set(&self, level: f64) -> Option<(f64, bool)> {
        self.put(&format!("Volume/{:.2}", level.clamp(0.0, 100.0) / 100.0))
    }

    fn mute(&self, on: bool) -> Option<(f64, bool)> {
        let word = if self.streamer { "isMuted" } else { "Mute" };
        self.put(&format!("{word}/{on}"))
    }

    fn put(&self, what: &str) -> Option<(f64, bool)> {
        let mix = if self.streamer {
            "streamer/monitoring"
        } else {
            "classic"
        };
        let path = format!("/volumeSettings/{mix}/Master/{what}");
        http("PUT", self.port, &path, false)?;
        self.level()
    }

    /// The master volume in whole percent, and whether it is muted.
    fn read(&self, answer: &str) -> Option<(f64, bool)> {
        let answer: Value = serde_json::from_str(answer).ok()?;
        let masters = &answer["masters"];
        let master = if self.streamer {
            &masters["stream"]["monitoring"]
        } else {
            &masters["classic"]
        };
        let level = (master["volume"].as_f64()? * 100.0).round();
        Some((level, master["muted"].as_bool()?))
    }
}

/// "https://127.0.0.1:6327" and "127.0.0.1:6327" are both 6327. Other machines are not asked.
fn port_of(address: &Value) -> Option<u16> {
    let address = address.as_str()?;
    let address = address.rsplit("//").next()?;
    address
        .strip_prefix("127.0.0.1:")?
        .trim_end_matches('/')
        .parse()
        .ok()
}

/// Closes a WinHTTP handle when it is no longer needed.
struct Handle(*mut std::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Asks a program on this PC.
fn http(verb: &str, port: u16, path: &str, secure: bool) -> Option<String> {
    unsafe {
        let direct = WINHTTP_ACCESS_TYPE_NO_PROXY;
        let open = Handle(WinHttpOpen(w!("WinLoaf"), direct, None, None, 0));
        WinHttpSetTimeouts(open.0, 1000, 1000, 1500, 1500).ok()?;
        let to = Handle(WinHttpConnect(open.0, w!("127.0.0.1"), port, 0));
        let flags = if secure {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let (verb, path) = (HSTRING::from(verb), HSTRING::from(path));
        let ask = Handle(WinHttpOpenRequest(
            to.0,
            &verb,
            &path,
            None,
            None,
            std::ptr::null(),
            flags,
        ));
        if ask.0.is_null() {
            return None;
        }
        if secure {
            // SteelSeries signs its own certificate. The other end is this very PC.
            let any = SECURITY_FLAG_IGNORE_UNKNOWN_CA
                | SECURITY_FLAG_IGNORE_CERT_CN_INVALID
                | SECURITY_FLAG_IGNORE_CERT_DATE_INVALID
                | SECURITY_FLAG_IGNORE_CERT_WRONG_USAGE;
            let any = any.to_le_bytes();
            WinHttpSetOption(Some(ask.0), WINHTTP_OPTION_SECURITY_FLAGS, Some(&any)).ok()?;
        }
        WinHttpSendRequest(ask.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(ask.0, std::ptr::null_mut()).ok()?;
        let mut text = Vec::new();
        let mut part = [0u8; 4096];
        loop {
            let mut got = 0;
            WinHttpReadData(ask.0, part.as_mut_ptr().cast(), part.len() as u32, &mut got).ok()?;
            if got == 0 {
                break;
            }
            text.extend_from_slice(&part[..got as usize]);
        }
        String::from_utf8(text).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_program_and_asks_only_this_pc() {
        let session = r"{0.0.0}.{a}|\Device\HarddiskVolume3\Tunes\Tunes.exe%b{b}|1%b42";
        assert_eq!(program(session), r"\Device\HarddiskVolume3\Tunes\Tunes.exe");
        assert_eq!(program(""), "");
        for (address, port) in [
            ("https://127.0.0.1:6327", Some(6327)),
            ("127.0.0.1:6327/", Some(6327)),
            ("http://example.com:80", None),
            ("127.0.0.1", None),
        ] {
            assert_eq!(port_of(&json!(address)), port, "{address}");
        }
    }
}
