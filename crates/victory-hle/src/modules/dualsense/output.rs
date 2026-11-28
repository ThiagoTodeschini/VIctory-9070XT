//! What a DualSense is sent: the title's motors, its trigger motors, and a
//! resistance of the player's choosing in L2 and R2.
//!
//! The title is an Xbox title. It asks for the Xbox pad's four motors
//! (GameInput's rumble levels: low and high frequency, then the motors in
//! the left and right triggers) and has nothing for adaptive triggers, which
//! an Xbox pad has not. So here:
//! - the two motors run the DualSense's compatible vibration;
//! - a trigger whose motor the title runs vibrates (the adaptive trigger's
//!   vibration effect, as strong as the title's level);
//! - otherwise a trigger holds the resistance `VICTORY_DS_L2` /
//!   `VICTORY_DS_R2` name (default: light on L2, medium on R2). It does not
//!   follow the weapon or the vehicle: the title does not tell.
//!
//! The report layouts are those of Linux's `hid-playstation` and SDL's
//! `SDL_hidapi_ps5.c`: the 47 bytes both transports share, after 0x02 on USB,
//! after 0x31, a sequence and a tag on Bluetooth, which ends in a CRC-32
//! seeded with 0xA2. The trigger effects are encoded as `dualsensectl`
//! writes them (off 0x05, feedback 0x21, weapon 0x25, vibration 0x26).
//!
//! Switches:
//! - `VICTORY_DS_OUTPUT=0`: nothing is sent (the pad is only read).
//! - `VICTORY_DS_RUMBLE`: the motors' scale, 0 to 1 (default 1; 0: still).
//! - `VICTORY_DS_TRIGGER_RUMBLE=0`: the title's trigger motors are not passed on.
//! - `VICTORY_DS_TRIGGER_HZ`: the frequency they vibrate at (default 40).
//! - `VICTORY_DS_L2`, `VICTORY_DS_R2`: `off`, `light`, `medium`, `strong`,
//!   `weapon` (gives way at the end, like a gun's trigger), or
//!   `feedback:P:S` (from zone P 0-9 on, strength S 1-8),
//!   `weapon:A:B:S` (from zone A 2-7 to B A+1-8), `vibration:P:A:F`.
//!   Portuguese names work too: `desligado`, `leve`, `medio`, `forte`, `arma`.
//!
//! A DualSense keeps a trigger's resistance and a motor's speed until it is
//! told otherwise, so [`switch_off`] runs as the title ends, and
//! `victory pad-off` does it after a run that ended any other way.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HIDD_ATTRIBUTES, HIDP_CAPS, HIDP_STATUS_SUCCESS, HidD_FreePreparsedData, HidD_GetAttributes,
    HidD_GetFeature, HidD_GetPreparsedData, HidP_GetCaps,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, WriteFile,
};

use super::{DUALSENSE, DUALSENSE_EDGE, SONY};

/// One trigger's effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    /// No resistance.
    Off,
    /// Resistance from zone `position` (0-9) to the end, `strength` 1-8.
    Feedback { position: u8, strength: u8 },
    /// Resistance from zone `start` (2-7) that gives way at zone `end`
    /// (`start` + 1 to 8), like a gun's trigger; `strength` 1-8.
    Weapon { start: u8, end: u8, strength: u8 },
    /// Vibration from zone `position` (0-9) on, `amplitude` 1-8, at
    /// `frequency` Hz.
    Vibration {
        position: u8,
        amplitude: u8,
        frequency: u8,
    },
}

const LIGHT: Effect = Effect::Feedback {
    position: 3,
    strength: 2,
};
const MEDIUM: Effect = Effect::Feedback {
    position: 2,
    strength: 4,
};
const STRONG: Effect = Effect::Feedback {
    position: 1,
    strength: 7,
};
const WEAPON: Effect = Effect::Weapon {
    start: 4,
    end: 7,
    strength: 6,
};

impl Effect {
    /// Whether the pad takes these parameters (`dualsensectl`'s ranges).
    fn valid(self) -> bool {
        match self {
            Effect::Off => true,
            Effect::Feedback { position, strength } => position <= 9 && (1..=8).contains(&strength),
            Effect::Weapon {
                start,
                end,
                strength,
            } => (2..=7).contains(&start) && end > start && end <= 8 && (1..=8).contains(&strength),
            Effect::Vibration {
                position,
                amplitude,
                frequency,
            } => position <= 9 && (1..=8).contains(&amplitude) && frequency > 0,
        }
    }

    /// The trigger's 11 bytes in the output report: its mode, then the
    /// mode's parameters.
    fn bytes(self) -> [u8; 11] {
        let mut b = [0u8; 11];
        match self {
            Effect::Off => b[0] = 0x05,
            Effect::Feedback { position, strength } => zones(&mut b, 0x21, position, strength, 0),
            Effect::Vibration {
                position,
                amplitude,
                frequency,
            } => zones(&mut b, 0x26, position, amplitude, frequency),
            Effect::Weapon {
                start,
                end,
                strength,
            } => {
                let ends = (1u16 << start) | (1u16 << end);
                b[0] = 0x25;
                b[1..3].copy_from_slice(&ends.to_le_bytes());
                b[3] = strength - 1;
            }
        }
        b
    }
}

/// An effect over the zones from `position` to the last (9): a bit for each
/// zone it covers, then 3 bits per zone of its strength less one; and for a
/// vibration its frequency in Hz.
fn zones(b: &mut [u8; 11], mode: u8, position: u8, strength: u8, frequency: u8) {
    let (mut covered, mut force) = (0u16, 0u32);
    for zone in position..10 {
        covered |= 1 << zone;
        force |= u32::from(strength - 1) << (3 * u32::from(zone));
    }
    b[0] = mode;
    b[1..3].copy_from_slice(&covered.to_le_bytes());
    b[3..7].copy_from_slice(&force.to_le_bytes());
    b[9] = frequency;
}

/// An effect as `VICTORY_DS_L2` / `VICTORY_DS_R2` name it; `None` when the
/// name or its numbers are not understood.
fn parse_effect(text: &str) -> Option<Effect> {
    let text = text.trim().to_ascii_lowercase();
    let mut parts = text.split(':');
    let kind = parts.next()?.trim().to_owned();
    let numbers = parts
        .map(|p| p.trim().parse::<u8>().ok())
        .collect::<Option<Vec<u8>>>()?;
    let effect = match (kind.as_str(), numbers.as_slice()) {
        ("off" | "none" | "0" | "desligado", []) => Effect::Off,
        ("light" | "leve", []) => LIGHT,
        ("medium" | "medio", []) => MEDIUM,
        ("strong" | "forte", []) => STRONG,
        ("weapon" | "arma", []) => WEAPON,
        ("feedback", &[position, strength]) => Effect::Feedback { position, strength },
        ("weapon" | "arma", &[start, end, strength]) => Effect::Weapon {
            start,
            end,
            strength,
        },
        ("vibration", &[position, amplitude, frequency]) => Effect::Vibration {
            position,
            amplitude,
            frequency,
        },
        _ => return None,
    };
    effect.valid().then_some(effect)
}

/// The switches, read once.
struct Config {
    on: bool,
    rumble: f32,
    trigger_rumble: bool,
    trigger_hz: u8,
    l2: Effect,
    r2: Effect,
}

fn config() -> &'static Config {
    static CONFIG: OnceLock<Config> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let var = |name: &str| std::env::var(name).ok();
        let off = |name: &str| var(name).is_some_and(|v| v.trim() == "0");
        let effect = |name: &str, default: Effect| match var(name) {
            None => default,
            Some(text) => parse_effect(&text).unwrap_or_else(|| {
                tracing::warn!(name, text, "DualSense: trigger effect not understood; its default is kept");
                default
            }),
        };
        Config {
            on: !off("VICTORY_DS_OUTPUT"),
            rumble: var("VICTORY_DS_RUMBLE")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .map_or(1.0, |v| v.clamp(0.0, 1.0)),
            trigger_rumble: !off("VICTORY_DS_TRIGGER_RUMBLE"),
            trigger_hz: var("VICTORY_DS_TRIGGER_HZ")
                .and_then(|v| v.trim().parse::<u8>().ok())
                .filter(|&hz| hz > 0)
                .unwrap_or(40),
            l2: effect("VICTORY_DS_L2", LIGHT),
            r2: effect("VICTORY_DS_R2", MEDIUM),
        }
    })
}

/// What the pad is to do: its motors' speeds and each trigger's effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Output {
    left_motor: u8,
    right_motor: u8,
    left: Effect,
    right: Effect,
}

impl Output {
    /// At rest: motors still, no effect in either trigger.
    const OFF: Output = Output {
        left_motor: 0,
        right_motor: 0,
        left: Effect::Off,
        right: Effect::Off,
    };
}

/// A level the title sent, 0 to 1 (anything else is 0).
fn level(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

/// What the pad does for the title's four motor levels.
fn output(config: &Config, levels: [f32; 4]) -> Output {
    let motor = |v: f32| (level(v) * config.rumble * 255.0).round() as u8;
    let trigger = |v: f32, fixed: Effect| {
        let v = level(v);
        if config.trigger_rumble && v >= 1.0 / 16.0 {
            Effect::Vibration {
                position: 0,
                amplitude: ((v * 8.0).ceil() as u8).clamp(1, 8),
                frequency: config.trigger_hz,
            }
        } else {
            fixed
        }
    };
    Output {
        left_motor: motor(levels[0]),
        right_motor: motor(levels[1]),
        left: trigger(levels[2], config.l2),
        right: trigger(levels[3], config.r2),
    }
}

/// The bytes both transports share (Sony's "common" part).
const COMMON: usize = 47;
/// USB: report 0x02, then the common part.
const USB_LEN: usize = 1 + COMMON;
/// Bluetooth: report 0x31, a sequence, a tag, the common part, reserved
/// bytes, and the CRC at 74.
const BT_LEN: usize = 78;

/// How a pad takes output reports.
#[derive(Clone, Copy, Debug)]
struct Shape {
    /// The length Windows writes an output report at.
    report_len: usize,
    bluetooth: bool,
    /// Firmware 2.24 on: the improved rumble emulation.
    vibration_v2: bool,
}

/// The report that takes the pad from `sent` (`None`: not known, so every
/// part goes) to `next`; only the parts that change are flagged.
fn report(next: &Output, sent: Option<&Output>, shape: Shape, seq: u8) -> Vec<u8> {
    let mut c = [0u8; COMMON];
    if sent.is_none_or(|s| (s.left_motor, s.right_motor) != (next.left_motor, next.right_motor)) {
        // The motors drive the actuators ("haptics select"), as rumble.
        c[0] |= 0x02;
        if shape.vibration_v2 {
            c[38] |= 0x04;
            c[2] = next.right_motor;
            c[3] = next.left_motor;
        } else {
            // The older emulation: SDL halves it to match an Xbox pad.
            c[0] |= 0x01;
            c[2] = next.right_motor >> 1;
            c[3] = next.left_motor >> 1;
        }
    }
    if sent.is_none_or(|s| s.right != next.right) {
        c[0] |= 0x04;
        c[10..21].copy_from_slice(&next.right.bytes());
    }
    if sent.is_none_or(|s| s.left != next.left) {
        c[0] |= 0x08;
        c[21..32].copy_from_slice(&next.left.bytes());
    }
    if shape.bluetooth {
        let mut r = vec![0u8; shape.report_len.max(BT_LEN)];
        r[0] = 0x31;
        r[1] = (seq & 0x0F) << 4;
        r[2] = 0x10;
        r[3..3 + COMMON].copy_from_slice(&c);
        let crc = crc32(&[&[0xA2], &r[..74]]);
        r[74..BT_LEN].copy_from_slice(&crc.to_le_bytes());
        r
    } else {
        let mut r = vec![0u8; shape.report_len.max(USB_LEN)];
        r[0] = 0x02;
        r[1..USB_LEN].copy_from_slice(&c);
        r
    }
}

/// CRC-32 (IEEE, reflected), as Bluetooth output reports carry it.
fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = !0u32;
    for &byte in parts.iter().flat_map(|p| p.iter()) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// A pad opened for output, with what it was sent last.
struct Link {
    handle: HANDLE,
    shape: Shape,
    firmware: Option<u16>,
    seq: u8,
    sent: Option<Output>,
}

// SAFETY: the handle is used under `LINK`'s lock only (and closed once).
unsafe impl Send for Link {}

impl Drop for Link {
    fn drop(&mut self) {
        // SAFETY: opened by `open`, closed here only.
        unsafe { CloseHandle(self.handle) };
    }
}

impl Link {
    /// Sends `next`; on success it is what the pad was sent last.
    fn send(&mut self, next: Output) -> bool {
        let bytes = report(&next, self.sent.as_ref(), self.shape, self.seq);
        let ok = write(self.handle, &bytes);
        if ok {
            self.sent = Some(next);
            self.seq = self.seq.wrapping_add(1) & 0x0F;
        }
        ok
    }
}

fn write(handle: HANDLE, report: &[u8]) -> bool {
    let mut put = 0u32;
    // SAFETY: a live handle and the report's own length.
    let ok = unsafe {
        WriteFile(
            handle,
            report.as_ptr(),
            report.len() as u32,
            &mut put,
            std::ptr::null_mut(),
        )
    };
    ok != 0
}

/// Opens the DualSense at `path` (NUL-terminated) for output reports;
/// `None` for anything else, or a pad that takes none.
fn open(path: &[u16]) -> Option<Link> {
    // SAFETY: a NUL-terminated device path.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    let close = |why: &str| {
        tracing::debug!(why, "DualSense output not opened");
        // SAFETY: opened above, not kept.
        unsafe { CloseHandle(handle) };
        None
    };
    // SAFETY: a plain Windows struct for which all zeroes is valid.
    let mut attributes: HIDD_ATTRIBUTES = unsafe { std::mem::zeroed() };
    attributes.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
    // SAFETY: a live HID handle and room for the attributes.
    let known = unsafe { HidD_GetAttributes(handle, &mut attributes) };
    if !known
        || attributes.VendorID != SONY
        || !matches!(attributes.ProductID, DUALSENSE | DUALSENSE_EDGE)
    {
        return close("not a DualSense");
    }
    let mut preparsed: isize = 0;
    // SAFETY: a live HID handle and room for the pointer.
    if !unsafe { HidD_GetPreparsedData(handle, &mut preparsed) } {
        return close("no HID description");
    }
    // SAFETY: a plain Windows struct for which all zeroes is valid.
    let mut caps: HIDP_CAPS = unsafe { std::mem::zeroed() };
    // SAFETY: the description is ours until freed just after.
    let status = unsafe { HidP_GetCaps(preparsed, &mut caps) };
    // SAFETY: from HidD_GetPreparsedData above.
    unsafe { HidD_FreePreparsedData(preparsed) };
    if status != HIDP_STATUS_SUCCESS || caps.OutputReportByteLength == 0 {
        return close("no output report");
    }
    // Firmware: feature report 0x20, its version at 44..46 (as SDL reads it).
    let mut info = vec![0u8; usize::from(caps.FeatureReportByteLength).max(64)];
    info[0] = 0x20;
    // SAFETY: a live HID handle and a buffer of the declared feature length.
    let firmware = unsafe { HidD_GetFeature(handle, info.as_mut_ptr().cast(), info.len() as u32) }
        .then(|| u16::from_le_bytes([info[44], info[45]]));
    Some(Link {
        handle,
        shape: Shape {
            report_len: usize::from(caps.OutputReportByteLength),
            // USB input reports are 64 bytes, Bluetooth's 78.
            bluetooth: caps.InputReportByteLength > 64,
            // SDL takes firmware it cannot read as up to date.
            vibration_v2: firmware.is_none_or(|v| v == 0 || v >= 0x0224),
        },
        firmware,
        seq: 0,
        sent: None,
    })
}

/// The open pad's output side.
static LINK: Mutex<Option<Link>> = Mutex::new(None);

/// The title's newest motor levels, and a count of their changes.
struct Wanted {
    levels: [f32; 4],
    changes: u64,
}

static WANTED: Mutex<Wanted> = Mutex::new(Wanted {
    levels: [0.0; 4],
    changes: 0,
});
static WAKE: Condvar = Condvar::new();
/// Set as the title ends: nothing more goes to the pad.
static ENDED: AtomicBool = AtomicBool::new(false);
static WRITER: Once = Once::new();

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The title's four motor levels (low and high frequency, left and right
/// trigger), for the DualSense that plays its first pad.
pub fn set_motors(levels: [f32; 4]) {
    if !config().on {
        return;
    }
    let levels = levels.map(level);
    let mut wanted = lock(&WANTED);
    if wanted.levels != levels {
        wanted.levels = levels;
        wanted.changes += 1;
        drop(wanted);
        WAKE.notify_one();
    }
}

/// While the reader has a pad open: its output side, let go on drop.
pub(super) struct Attached(bool);

impl Drop for Attached {
    fn drop(&mut self) {
        if self.0 {
            *lock(&LINK) = None;
        }
    }
}

/// Opens the output side of the pad the reader just opened at `path`.
pub(super) fn attach(path: &[u16]) -> Attached {
    let config = config();
    if !config.on || ENDED.load(Ordering::Acquire) {
        return Attached(false);
    }
    let Some(link) = open(path) else {
        tracing::info!("DualSense: output reports cannot be written; no vibration or trigger effects");
        return Attached(false);
    };
    tracing::info!(
        bluetooth = link.shape.bluetooth,
        report = link.shape.report_len,
        firmware = %link
            .firmware
            .map_or("unknown".to_owned(), |v| format!("{:x}.{:02x}", v >> 8, v & 0xFF)),
        vibration_v2 = link.shape.vibration_v2,
        l2 = ?config.l2,
        r2 = ?config.r2,
        trigger_rumble = config.trigger_rumble,
        trigger_hz = config.trigger_hz,
        rumble = config.rumble,
        "DualSense output: vibration, the title's trigger motors as trigger vibration, and a resistance in L2 and R2"
    );
    *lock(&LINK) = Some(link);
    WRITER.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("dualsense-out".into())
            .spawn(writer);
    });
    // A new connection is sent everything at once.
    lock(&WANTED).changes += 1;
    WAKE.notify_one();
    Attached(true)
}

/// What the title asked of the pad over a minute, for the log.
struct Minute {
    since: Instant,
    reports: u32,
    failed: u32,
    motors: [f32; 2],
    triggers: [f32; 2],
}

impl Minute {
    fn new() -> Self {
        Self {
            since: Instant::now(),
            reports: 0,
            failed: 0,
            motors: [0.0; 2],
            triggers: [0.0; 2],
        }
    }

    fn saw(&mut self, levels: [f32; 4]) {
        for i in 0..2 {
            self.motors[i] = self.motors[i].max(levels[i]);
            self.triggers[i] = self.triggers[i].max(levels[2 + i]);
        }
    }

    fn log_when_due(&mut self) {
        if self.since.elapsed() < Duration::from_secs(60) {
            return;
        }
        if self.reports + self.failed > 0 {
            tracing::info!(
                reports = self.reports,
                not_sent = self.failed,
                motors = format_args!("{:.2}/{:.2}", self.motors[0], self.motors[1]),
                trigger_motors = format_args!("{:.2}/{:.2}", self.triggers[0], self.triggers[1]),
                "DualSense output in the last minute (the title's levels at their highest, left/right)"
            );
        }
        *self = Self::new();
    }
}

/// Sends the pad what the title wants whenever that changes, at most a
/// report every 8 ms: here rather than on the title's thread, which a write
/// to a pad that stopped answering would hold up.
fn writer() {
    let config = config();
    let mut seen = u64::MAX;
    let mut minute = Minute::new();
    let mut told_triggers = false;
    let mut told_failure = false;
    loop {
        let levels = {
            let mut wanted = lock(&WANTED);
            if wanted.changes == seen {
                wanted = WAKE
                    .wait_timeout(wanted, Duration::from_millis(500))
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
            seen = wanted.changes;
            wanted.levels
        };
        if ENDED.load(Ordering::Acquire) {
            return;
        }
        minute.saw(levels);
        if !told_triggers && (levels[2] > 0.0 || levels[3] > 0.0) {
            told_triggers = true;
            tracing::info!(
                left = levels[2],
                right = levels[3],
                "DualSense: the title runs the trigger motors"
            );
        }
        let next = output(config, levels);
        {
            let mut link = lock(&LINK);
            if let Some(link) = link.as_mut()
                && link.sent != Some(next)
            {
                if link.send(next) {
                    minute.reports += 1;
                } else {
                    minute.failed += 1;
                    if !told_failure {
                        told_failure = true;
                        // SAFETY: plain query.
                        let error = unsafe { GetLastError() };
                        tracing::warn!(error, "DualSense: an output report did not go out");
                    }
                }
            }
        }
        minute.log_when_due();
        std::thread::sleep(Duration::from_millis(8));
    }
}

/// Motors still and no effect in either trigger, as the title ends.
pub fn switch_off() {
    ENDED.store(true, Ordering::Release);
    WAKE.notify_all();
    // On a thread of its own, waited for a short while: a write to a pad
    // that stopped answering must not hold up the end.
    let (done, wait) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("dualsense-off".into())
        .spawn(move || {
            if let Some(link) = lock(&LINK).as_mut() {
                link.sent = None;
                link.send(Output::OFF);
            }
            let _ = done.send(());
        });
    if spawned.is_ok() {
        let _ = wait.recv_timeout(Duration::from_millis(300));
    }
}

/// `victory pad-off`: finds a DualSense and switches its motors and trigger
/// effects off, after a run that ended without doing it (a crash). `false`
/// when no DualSense took the report.
pub fn switch_off_standalone() -> bool {
    super::device_paths()
        .iter()
        .filter_map(|path| open(path))
        .any(|mut link| link.send(Output::OFF))
}

#[cfg(test)]
mod tests {
    use super::*;

    const USB: Shape = Shape {
        report_len: 48,
        bluetooth: false,
        vibration_v2: true,
    };

    fn config(l2: Effect, r2: Effect) -> Config {
        Config {
            on: true,
            rumble: 1.0,
            trigger_rumble: true,
            trigger_hz: 40,
            l2,
            r2,
        }
    }

    #[test]
    fn effects_are_encoded_as_dualsensectl_writes_them() {
        assert_eq!(Effect::Off.bytes(), [0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        // zones 2-9, strength 4: 3 in each zone's 3 bits from bit 6 on
        assert_eq!(
            Effect::Feedback {
                position: 2,
                strength: 4
            }
            .bytes(),
            [0x21, 0xFC, 0x03, 0xC0, 0xB6, 0x6D, 0x1B, 0, 0, 0, 0]
        );
        assert_eq!(
            Effect::Weapon {
                start: 4,
                end: 7,
                strength: 6
            }
            .bytes(),
            [0x25, 0x90, 0x00, 5, 0, 0, 0, 0, 0, 0, 0]
        );
        // every zone, amplitude 8, 40 Hz
        assert_eq!(
            Effect::Vibration {
                position: 0,
                amplitude: 8,
                frequency: 40
            }
            .bytes(),
            [0x26, 0xFF, 0x03, 0xFF, 0xFF, 0xFF, 0x3F, 0, 0, 40, 0]
        );
    }

    #[test]
    fn effect_names_and_numbers_are_read() {
        assert_eq!(parse_effect("off"), Some(Effect::Off));
        assert_eq!(parse_effect(" Medium "), Some(MEDIUM));
        assert_eq!(parse_effect("leve"), Some(LIGHT));
        assert_eq!(parse_effect("arma"), Some(WEAPON));
        assert_eq!(
            parse_effect("feedback:0:8"),
            Some(Effect::Feedback {
                position: 0,
                strength: 8
            })
        );
        assert_eq!(
            parse_effect("weapon:2:8:1"),
            Some(Effect::Weapon {
                start: 2,
                end: 8,
                strength: 1
            })
        );
        assert_eq!(parse_effect("feedback:10:4"), None);
        assert_eq!(parse_effect("weapon:5:5:4"), None);
        assert_eq!(parse_effect("feedback:2:0"), None);
        assert_eq!(parse_effect("hard"), None);
        assert_eq!(parse_effect("feedback:x:4"), None);
    }

    #[test]
    fn the_title_motors_become_rumble_and_trigger_vibration() {
        let c = config(LIGHT, MEDIUM);
        let at_rest = output(&c, [0.0; 4]);
        assert_eq!(
            at_rest,
            Output {
                left_motor: 0,
                right_motor: 0,
                left: LIGHT,
                right: MEDIUM
            }
        );
        let o = output(&c, [1.0, 0.5, 0.0, 0.3]);
        assert_eq!((o.left_motor, o.right_motor), (255, 128));
        assert_eq!(o.left, LIGHT);
        assert_eq!(
            o.right,
            Effect::Vibration {
                position: 0,
                amplitude: 3,
                frequency: 40
            }
        );
        // levels out of range or not numbers are 0
        let o = output(&c, [f32::NAN, 7.0, -1.0, f32::INFINITY]);
        assert_eq!((o.left_motor, o.right_motor, o.left, o.right), (0, 255, LIGHT, MEDIUM));
        let quiet = Config {
            trigger_rumble: false,
            rumble: 0.5,
            ..config(Effect::Off, WEAPON)
        };
        let o = output(&quiet, [1.0, 0.0, 1.0, 1.0]);
        assert_eq!((o.left_motor, o.left, o.right), (128, Effect::Off, WEAPON));
    }

    #[test]
    fn a_usb_report_flags_only_what_changed() {
        let first = output(&config(LIGHT, MEDIUM), [0.0; 4]);
        let r = report(&first, None, USB, 0);
        assert_eq!(r.len(), 48);
        assert_eq!(r[0], 0x02);
        // everything the first time: motors (v2), both triggers
        assert_eq!(r[1], 0x02 | 0x04 | 0x08);
        assert_eq!(r[1 + 38], 0x04);
        assert_eq!(&r[11..22], &MEDIUM.bytes());
        assert_eq!(&r[22..33], &LIGHT.bytes());
        // then the motors only
        let next = Output {
            left_motor: 200,
            right_motor: 10,
            ..first
        };
        let r = report(&next, Some(&first), USB, 1);
        assert_eq!(r[1], 0x02);
        assert_eq!((r[3], r[4]), (10, 200));
        assert_eq!(&r[11..33], &[0u8; 22]);
        // the older firmware's emulation runs at half
        let old = Shape {
            vibration_v2: false,
            ..USB
        };
        let r = report(&next, Some(&first), old, 1);
        assert_eq!(r[1], 0x03);
        assert_eq!((r[3], r[4], r[1 + 38]), (5, 100, 0));
    }

    #[test]
    fn a_bluetooth_report_carries_its_crc() {
        // the CRC-32 check value
        assert_eq!(crc32(&[b"123456789"]), 0xCBF4_3926);
        let shape = Shape {
            report_len: 547,
            bluetooth: true,
            vibration_v2: true,
        };
        let r = report(&Output::OFF, None, shape, 3);
        assert_eq!(r.len(), 547);
        assert_eq!(&r[..3], &[0x31, 0x30, 0x10]);
        assert_eq!(r[3], 0x02 | 0x04 | 0x08);
        assert_eq!(&r[3 + 10..3 + 21], &Effect::Off.bytes());
        let crc = crc32(&[&[0xA2], &r[..74]]);
        assert_eq!(&r[74..78], &crc.to_le_bytes());
        assert!(r[78..].iter().all(|&b| b == 0));
    }
}
