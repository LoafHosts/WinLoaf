//! Night light. Seelen 2.9.0 comes as a Store package, and what it writes here ends up in a private
//! copy that Windows never reads (Seelen-UI issue 2158). This program is not in the package.

use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_registry::{CURRENT_USER, Type};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";
/// Starts the record, and once more the state inside it.
const HEAD: [u8; 4] = [0x43, 0x42, 1, 0];
/// The field that is only there while it is on.
const ON: u8 = 0x10;
/// Seconds from 1601, where Windows starts to count, to 1970.
const SINCE_1601: u64 = 11_644_473_600;

/// Switches it if `wish` says so, and tells whether it is on.
pub fn change(wish: &Value) -> Option<bool> {
    let key = CURRENT_USER.create(KEY).ok()?;
    if let Some(on) = wish["on"].as_bool() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        // Windows skips a record that is not newer than the last one, and they only count seconds.
        let last = key.get_value("Data").ok().and_then(|d| written(&d));
        let now = now.max(last.unwrap_or(0) + 1);
        key.set_bytes("Data", Type::Bytes, &record(on, now)).ok()?;
    }
    is_on(&key.get_value("Data").ok()?)
}

fn is_on(record: &[u8]) -> Option<bool> {
    let state = record.windows(4).skip(1).position(|w| w == HEAD)? + 1;
    Some(*record.get(state + HEAD.len())? == ON)
}

/// The second it was written in.
fn written(record: &[u8]) -> Option<u64> {
    let number = record.get(10..)?;
    let end = number.iter().take(6).position(|b| b & 0x80 == 0)?;
    let parts = number[..=end].iter().rev();
    Some(parts.fold(0, |n, b| n << 7 | u64::from(b & 0x7f)))
}

fn record(on: bool, now: u64) -> Vec<u8> {
    let mut state = HEAD.to_vec();
    if on {
        state.extend([ON, 0]);
    }
    state.extend([0xd0, 0x0a, 0x02, 0xc6, 0x14]);
    number(&mut state, (now + SINCE_1601) * 10_000_000);
    state.push(0);

    let mut all = HEAD.to_vec();
    all.extend([0x0a, 2, 1, 0, 0x2a, 6]);
    number(&mut all, now);
    all.extend([0x2a, 0x2b, 0x0e]);
    number(&mut all, state.len() as u64);
    all.extend(state);
    all.extend([0; 3]);
    all
}

/// Seven bits a byte, the lowest first.
fn number(to: &mut Vec<u8>, mut n: u64) {
    while n > 0x7f {
        to.push(n as u8 | 0x80);
        n >>= 7;
    }
    to.push(n as u8);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_windows_writes_and_writes_the_same_way() {
        let fresh = [
            0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 6, 0xe4, 0x87, 0xb1, 0xd8, 6, 0x2a, 0x2b, 0x0e,
            5, 0x43, 0x42, 1, 0, 0, 0, 0, 0,
        ];
        assert_eq!(is_on(&fresh), Some(false));
        assert_eq!(is_on(&fresh[..12]), None);
        assert_eq!(written(&fresh), Some(1_795_965_924));
        assert_eq!((written(&fresh[..12]), written(&[])), (None, None));

        // The same second as in the record above.
        let (on, off) = (record(true, 1_795_965_924), record(false, 1_795_965_924));
        assert_eq!((is_on(&on), is_on(&off)), (Some(true), Some(false)));
        assert_eq!(on[..18], fresh[..18]);
        // The length of the state, which three zeros follow.
        assert_eq!(usize::from(on[18]), on.len() - 19 - 3);
    }
}
