//! The title's own level-of-detail settings (`VICTORY_LOD_SCALE`,
//! `VICTORY_SMALL_CULL`, `VICTORY_VEHICLE_LOD_BIAS`; each off without it): how
//! far the world is drawn in detail, how small on the screen a thing may be
//! before it is left out, and how soon vehicles change to simpler models.
//! Four places in the title's code are changed at load to take the value
//! given instead of the one in its settings: three where the settings are
//! applied and one where the world is loaded.
//!
//! Why: with list calls written down (`VICTORY_THIN`) the frame is as long as
//! it takes to translate the longest lists, a call after the other on one
//! thread each (measured 30 November: 57,000 calls and 8,500 draws a frame in
//! 29.5 ms; a place with 4,500 draws, 22 ms; more translating threads, faster
//! cores for the title and a card with time to spare change nothing). Fewer
//! draws are fewer calls, and these settings are the title's own way to draw
//! fewer.
//!
//! What the title does (game_scarlett_master.exe 1.0.2.1, image offsets), in
//! the function that applies its settings, +0x22434a0 (the one
//! [`crate::resolution`] and [`crate::frame_rate`] change too):
//!
//! - +0x224360a: the settings' scale of distances (+0xd4 of the settings
//!   object) goes to +0xa15e200 and, in `xmm0`, to +0x5edebc0, which keeps a
//!   distance made of it at +0x6b520b0: `clamp(scale, 0, 1) * 950 + 50`
//!   metres, or with another longest distance than 1000 m once the title's
//!   tunables are loaded (the byte at +0x9aa53b8; tunable 0x62468868).
//! - +0x2243651: the settings' threshold for small things (+0x10c) goes to
//!   +0x684984c, which seven places read (into a culling record's +0x20).
//! - +0x2243720: the settings' bias for vehicles' models (+0x184) goes, in
//!   `xmm0`, to +0x5eef340, which only stores it at +0x8fe0850; +0x5518790
//!   multiplies vehicles' distances by `bias + 1`.
//!
//! And in +0x1df5040, which only +0x5bfd96a calls, on the way the world is
//! loaded (from +0x21c1910 for a start of kind 4, and from +0x21b7680; not
//! for a start of a session alone, kind 8): the scale and the three numbers
//! after it are all set to 1.0 again (+0x1df5044), whatever the settings
//! said. With the title's own settings that changes nothing (the scale in
//! them is 1.0 here: `lodScale` in the settings.xml the title saved); with
//! another scale it undid it: read from the running title on 30 November,
//! +0xa15e200 held the 0.25 asked for in the menus and 1.0 ten seconds into
//! the world, the distance, the threshold and the bias staying as asked, and
//! the draws of a frame were as many as without the switches (8,600). With
//! the fourth site it holds 0.25 in the world too, and a frame has 7,200
//! draws at 0.35, 2.5 and 0.5.
//!
//! What reads the scale: +0x45f460, which returns it, or the larger of it
//! and 1.0 in a state of the title's that was not found out (a bit at
//! +0xab44324, or +0x45f4a0), and +0x3e579ed, which divides by it what
//! +0x45f460 returned times a base and keeps that at +0xa15e20c (two places
//! compare it with 1.5). In that state the title's own scale gives 1 there
//! and a scale asked for gives its inverse: not seen to matter, not ruled
//! out.
//!
//! No other instruction that names them stores to +0x684984c or +0x8fe0850;
//! +0xa15e200 is also among 32 bytes zeroed at +0x5c7c855, from the
//! initialisers that run before any setting is applied. Stores through a
//! pointer were not looked for.
//!
//! Here each load of the setting becomes the value itself, and the world's
//! loading stores the scale asked for in place of 1.0; the scale is changed
//! in both places or in neither. Each site's bytes
//! are compared before anything is written; a site whose bytes differ is left
//! alone and said so (another build of the title). The settings themselves
//! are left as they are.
//!
//! The three sites in the settings' function and the values to try are from
//! ToLIManl's VIctory-Hydra (commit ecbd78b, "RAGE 9 LOD/cull engine knobs"),
//! whose README claims a third fewer draws of the world at 0.35, 2.5 and 0.5
//! and gives 0.50 and 0.75 as the scales of a Series S and a Series X (here
//! it is 1.0), 1.0 as the threshold and 0.0 as the bias. The site in the
//! world's loading is not in it.

use crate::frame_rate::Patched;
use crate::resolution::Site;

/// Whether a switch's text means "as the title has it".
fn stock(spec: &str) -> bool {
    let s = spec.trim();
    s.is_empty() || s == "0" || s.eq_ignore_ascii_case("off") || s.eq_ignore_ascii_case("stock")
}

/// `0.35` → 0.35: the title's scale of distances, from 0.05 to 1.
pub fn parse_scale(spec: &str) -> Option<f32> {
    spec.trim().parse::<f32>().ok().filter(|v| v.is_finite() && (0.05..=1.0).contains(v))
}

/// `2.5` → 2.5: the title's threshold for small things, from 0.25 to 16.
pub fn parse_small(spec: &str) -> Option<f32> {
    spec.trim().parse::<f32>().ok().filter(|v| v.is_finite() && (0.25..=16.0).contains(v))
}

/// `0.5` → 0.5: the title's bias for vehicles' models, from -0.9 to 4. The
/// title multiplies by `bias + 1` (+0x55187a4): at -1 every vehicle's
/// distance would be nothing, below it less than nothing.
pub fn parse_bias(spec: &str) -> Option<f32> {
    spec.trim().parse::<f32>().ok().filter(|v| v.is_finite() && (-0.9..=4.0).contains(v))
}

/// A switch read: `None` if unset, "as the title has it" or malformed (said
/// why).
fn asked(name: &str, parse: fn(&str) -> Option<f32>, expected: &str) -> Option<f32> {
    let spec = std::env::var(name).ok()?;
    if stock(&spec) {
        return None;
    }
    let value = parse(&spec);
    if value.is_none() {
        eprintln!("VIctory: {name}={spec}: expected {expected}, or 0 / off / stock for the title's own");
    }
    value
}

/// `VICTORY_LOD_SCALE=<0.05 to 1>`; unset, empty, `0`, `off` or `stock`: the
/// title's own, as with the two below.
pub fn asked_scale() -> Option<f32> {
    asked("VICTORY_LOD_SCALE", parse_scale, "a scale from 0.05 to 1")
}

/// `VICTORY_SMALL_CULL=<0.25 to 16>`.
pub fn asked_small() -> Option<f32> {
    asked("VICTORY_SMALL_CULL", parse_small, "a threshold from 0.25 to 16")
}

/// `VICTORY_VEHICLE_LOD_BIAS=<-0.9 to 4>` (`0` is the title's own, which is
/// 0 too; `0.0` puts 0 there).
pub fn asked_bias() -> Option<f32> {
    asked("VICTORY_VEHICLE_LOD_BIAS", parse_bias, "a bias from -0.9 to 4")
}

/// The distance in metres the title makes of a scale (+0x5edebc0) while
/// its longest distance is the 1000 m it starts with.
pub fn metres(scale: f32) -> f32 {
    scale.clamp(0.0, 1.0) * 950.0 + 50.0
}

/// Where the title keeps the scale, the threshold and the bias, the
/// function the bias is handed to, and the 1.0 the world's loading spreads
/// over the scale and the three numbers after it.
pub const ONE: usize = 0x5fc6ed8;
pub const SCALE_KEPT: usize = 0xa15e200;
pub const SMALL_KEPT: usize = 0x684984c;
pub const BIAS_KEPT: usize = 0x8fe0850;
pub const BIAS_SETTER: usize = 0x5eef340;

/// +0x224360a: the scale loaded and stored; the call that follows takes it
/// in `xmm0`.
pub const SCALE: Site = Site {
    at: 0x224360a,
    what: "the settings' scale of distances",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0xd4, 0x00, 0x00, 0x00, // vmovss xmm0, [rsi+0d4h]
        0xc5, 0xfa, 0x11, 0x05, 0xe6, 0xab, 0xf1, 0x07, // vmovss [+0xa15e200], xmm0
    ],
};

/// +0x1df5044 to +0x1df5071, in the function the world's loading calls,
/// between its `sub rsp, 28h` and its first call: the scale and the three
/// numbers after it set to 1.0, and three more of the same block's fields.
pub const WORLD: Site = Site {
    at: 0x1df5044,
    what: "the scale the world is loaded with",
    bytes: &[
        0xc4, 0xe2, 0x79, 0x18, 0x05, 0x8b, 0x1e, 0x1d, 0x04, // vbroadcastss xmm0, [+0x5fc6ed8]
        0xc5, 0xf8, 0x11, 0x05, 0xab, 0x91, 0x36, 0x08, // vmovups [+0xa15e200], xmm0
        0x48, 0xc7, 0x05, 0xb0, 0x91, 0x36, 0x08, 0x00, 0x00, 0x00, 0x00, // mov qword [+0xa15e210], 0
        0xc7, 0x05, 0xae, 0x91, 0x36, 0x08, 0x00, 0x00, 0x20, 0x41, // mov dword [+0xa15e218], 10.0
        0x80, 0x25, 0xc7, 0x91, 0x36, 0x08, 0xc1, // and byte [+0xa15e238], 0c1h
    ],
};

/// +0x2243651: the threshold loaded and stored.
pub const SMALL: Site = Site {
    at: 0x2243651,
    what: "the settings' threshold for small things",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0x0c, 0x01, 0x00, 0x00, // vmovss xmm0, [rsi+10ch]
        0xc5, 0xfa, 0x11, 0x05, 0xeb, 0x61, 0x60, 0x04, // vmovss [+0x684984c], xmm0
    ],
};

/// +0x2243720: the bias loaded and handed to [`BIAS_SETTER`].
pub const BIAS: Site = Site {
    at: 0x2243720,
    what: "the settings' bias for vehicles' models",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0x84, 0x01, 0x00, 0x00, // vmovss xmm0, [rsi+184h]
        0xe8, 0x13, 0xbc, 0xca, 0x03, // call +0x5eef340
    ],
};

/// +0x5eef340, all of it: the bias stored. Only compared: the call to it is
/// what [`bias_code`] leaves out.
pub const BIAS_STORED: Site = Site {
    at: BIAS_SETTER,
    what: "the function that stores the bias",
    bytes: &[0xc5, 0xfa, 0x11, 0x05, 0x08, 0x15, 0x0f, 0x03, 0xc3], // vmovss [+0x8fe0850], xmm0 ; ret
};

/// `rel32` from the end of an instruction at image offset `next` to `to`.
fn rel(to: usize, next: usize) -> [u8; 4] {
    ((to as i64 - next as i64) as i32).to_le_bytes()
}

/// What goes over a load and store of 16 bytes at `site` for `value` kept at
/// `kept`: `mov eax, value ; mov [kept], eax ; vmovd xmm0, eax ; nop`. As
/// after the title's own two instructions, the value is stored and in `xmm0`;
/// `eax` is free there (a call's result nobody reads before the first site, a
/// value already stored before the second, and a call follows both).
fn stored_code(site: &Site, kept: usize, value: f32) -> Vec<u8> {
    let mut c = vec![0xb8]; // mov eax, imm32
    c.extend(value.to_bits().to_le_bytes());
    c.extend([0x89, 0x05]); // mov [rip+d], eax
    c.extend(rel(kept, site.at + c.len() + 4));
    c.extend([0xc5, 0xf9, 0x6e, 0xc0]); // vmovd xmm0, eax
    c.resize(site.bytes.len(), 0x90);
    c
}

/// What goes at [`SCALE`] for `scale` (the same length).
pub fn scale_code(scale: f32) -> Vec<u8> {
    stored_code(&SCALE, SCALE_KEPT, scale)
}

/// What goes at [`WORLD`] for `scale` (the same length): the same stores
/// through `rax`, which is shorter, and the scale stored over the first 1.0.
/// `rax` is free there (nothing reads it before the call that follows, whose
/// result it then is); `xmm0` and the flags are left as the title's own
/// instructions leave them (four times 1.0, and those of the last `and`).
pub fn world_code(scale: f32) -> Vec<u8> {
    let at = WORLD.at;
    let mut c = vec![0x48, 0x8d, 0x05]; // lea rax, [rip+d]
    c.extend(rel(SCALE_KEPT, at + c.len() + 4));
    c.extend([0xc4, 0xe2, 0x79, 0x18, 0x05]); // vbroadcastss xmm0, [rip+d]
    c.extend(rel(ONE, at + c.len() + 4));
    c.extend([0xc5, 0xf8, 0x11, 0x00]); // vmovups [rax], xmm0
    c.extend([0xc7, 0x00]); // mov dword [rax], scale
    c.extend(scale.to_bits().to_le_bytes());
    c.extend([0x48, 0x83, 0x60, 0x10, 0x00]); // and qword [rax+10h], 0
    c.extend([0xc7, 0x40, 0x18, 0x00, 0x00, 0x20, 0x41]); // mov dword [rax+18h], 10.0
    c.extend([0x80, 0x60, 0x38, 0xc1]); // and byte [rax+38h], 0c1h
    c.resize(WORLD.bytes.len(), 0x90);
    c
}

/// What goes at [`SMALL`] for `threshold` (the same length).
pub fn small_code(threshold: f32) -> Vec<u8> {
    stored_code(&SMALL, SMALL_KEPT, threshold)
}

/// What goes at [`BIAS`] for `bias` (the same length): `mov dword [kept],
/// bias ; nop`, in place of the load and of the call to the function that
/// does nothing but that store ([`BIAS_STORED`]). `xmm0` keeps what it had: a
/// call that takes its first argument in `ecx` follows.
pub fn bias_code(bias: f32) -> Vec<u8> {
    let mut c = vec![0xc7, 0x05]; // mov dword [rip+d], imm32
    c.extend(rel(BIAS_KEPT, BIAS.at + c.len() + 8));
    c.extend(bias.to_bits().to_le_bytes());
    c.resize(BIAS.bytes.len(), 0x90);
    c
}

/// Applies what the switches ask for; a line each in the log and on
/// standard output. Without the switches nothing is read or written.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its
/// code yet.
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize) {
    let mut wanted: Vec<(&Site, Vec<u8>, String)> = Vec::new();
    if let Some(s) = asked_scale() {
        // Both or neither: with the first alone the scale would hold in the
        // menus and be 1.0 again in the world, and the log would say done.
        // SAFETY: the caller's promise.
        let found = [&SCALE, &WORLD].map(|site| unsafe { crate::resolution::matches(base, size, site) });
        if found == [Patched::Done; 2] {
            wanted.push((&SCALE, scale_code(s), format!("{s}, {:.0} m", metres(s))));
            wanted.push((&WORLD, world_code(s), format!("{s}")));
        } else {
            tracing::warn!(settings = ?found[0], world = ?found[1], "level of detail: the scale is not patched, one of its two places is not the one expected (another build?)");
            println!(
                "level of detail: the scale ({s}) is not patched: {} at title+{:#x}: {:?}; {} at title+{:#x}: {:?}",
                SCALE.what, SCALE.at, found[0], WORLD.what, WORLD.at, found[1]
            );
        }
    }
    if let Some(t) = asked_small() {
        wanted.push((&SMALL, small_code(t), format!("{t}")));
    }
    if let Some(b) = asked_bias() {
        // SAFETY: the caller's promise.
        match unsafe { crate::resolution::matches(base, size, &BIAS_STORED) } {
            Patched::Done => wanted.push((&BIAS, bias_code(b), format!("{b}"))),
            other => {
                tracing::warn!(site = %format!("{:#x}", BIAS_STORED.at), what = BIAS_STORED.what, "level of detail: the bias is not patched, that function is not the one expected (another build?)");
                println!("level of detail: {} at title+{:#x}: {other:?}", BIAS_STORED.what, BIAS_STORED.at);
            }
        }
    }
    for (site, code, value) in wanted {
        // SAFETY: the caller's promise.
        let done = unsafe { crate::resolution::write(base, size, site, &code) };
        let offset = format!("{:#x}", site.at);
        match done {
            Patched::Done => tracing::info!(site = %offset, what = site.what, value, "level of detail: patched"),
            Patched::Differs => tracing::warn!(site = %offset, what = site.what, "level of detail: not patched, the title's bytes there are not the ones expected (another build?)"),
            Patched::Failed(why) => tracing::warn!(site = %offset, what = site.what, why, "level of detail: not patched"),
        }
        println!("level of detail: {} ({value}) at title+{offset}: {done:?}", site.what);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_parse() {
        for s in ["", " ", "0", "off", "OFF", "stock", " Stock "] {
            assert!(stock(s), "{s:?}");
        }
        assert!(!stock("0.35"));
        assert!(!stock("0.0"), "a bias of zero written out is a value");
        assert_eq!(parse_scale("0.35"), Some(0.35));
        assert_eq!(parse_scale(" 1 "), Some(1.0));
        assert_eq!(parse_scale("0.01"), None);
        assert_eq!(parse_scale("1.5"), None);
        assert_eq!(parse_scale("nan"), None);
        assert_eq!(parse_scale("low"), None);
        assert_eq!(parse_small("2.5"), Some(2.5));
        assert_eq!(parse_small("0.1"), None);
        assert_eq!(parse_small("17"), None);
        assert_eq!(parse_bias("0.5"), Some(0.5));
        assert_eq!(parse_bias("-0.5"), Some(-0.5));
        assert_eq!(parse_bias("-1"), None, "the title multiplies by bias + 1");
        assert_eq!(parse_bias("0.0"), Some(0.0));
        assert_eq!(parse_bias("5"), None);
        assert_eq!(metres(0.5), 525.0);
        assert_eq!(metres(0.35), 382.5);
        assert_eq!(metres(2.0), 1000.0);
    }

    /// Where an instruction of `bytes` that ends at `end` (a `rel32` last)
    /// points, at image offset `at`.
    fn target(at: usize, bytes: &[u8], end: usize) -> usize {
        ((at + end) as i64 + i64::from(i32::from_le_bytes(bytes[end - 4..end].try_into().unwrap()))) as usize
    }

    /// The stores and the call in the bytes compared are the ones the
    /// replacements stand for.
    #[test]
    fn the_sites_are_the_titles() {
        assert_eq!(SCALE.bytes.len(), 16);
        assert_eq!(SCALE.bytes[..4], [0xc5, 0xfa, 0x10, 0x86]);
        assert_eq!(SCALE.bytes[4..8], 0xd4u32.to_le_bytes());
        assert_eq!(target(SCALE.at, SCALE.bytes, 16), SCALE_KEPT);
        assert_eq!(SMALL.bytes.len(), 16);
        assert_eq!(SMALL.bytes[4..8], 0x10cu32.to_le_bytes());
        assert_eq!(target(SMALL.at, SMALL.bytes, 16), SMALL_KEPT);
        assert_eq!(BIAS.bytes.len(), 13);
        assert_eq!(BIAS.bytes[4..8], 0x184u32.to_le_bytes());
        assert_eq!(BIAS.bytes[8], 0xe8);
        assert_eq!(target(BIAS.at, BIAS.bytes, 13), BIAS_SETTER);
        assert_eq!(BIAS_STORED.bytes.len(), 9);
        assert_eq!(target(BIAS_STORED.at, BIAS_STORED.bytes, 8), BIAS_KEPT);
        assert_eq!(BIAS_STORED.bytes[8], 0xc3);
        // The four sites are apart from each other and from those other
        // switches change (resolution, frame rate).
        let spans: Vec<(usize, usize)> = [&SCALE, &SMALL, &BIAS, &WORLD, &crate::resolution::OUTPUT]
            .iter()
            .map(|s| (s.at, s.at + s.bytes.len()))
            .chain(crate::frame_rate::SITES.iter().map(|s| (s.at, s.at + s.bytes.len())))
            .collect();
        for (i, a) in spans.iter().enumerate() {
            for b in &spans[i + 1..] {
                assert!(a.1 <= b.0 || b.1 <= a.0, "{a:x?} and {b:x?} overlap");
            }
        }
    }

    #[test]
    fn the_codes_store_the_value_where_the_title_keeps_it() {
        for (site, kept, code, value) in
            [(&SCALE, SCALE_KEPT, scale_code(0.35), 0.35f32), (&SMALL, SMALL_KEPT, small_code(2.5), 2.5f32)]
        {
            assert_eq!(code.len(), site.bytes.len());
            assert_eq!(code[0], 0xb8, "mov eax, imm32");
            assert_eq!(code[1..5], value.to_le_bytes());
            assert_eq!(code[5..7], [0x89, 0x05], "mov [rip+d], eax");
            assert_eq!(target(site.at, &code, 11), kept);
            assert_eq!(code[11..15], [0xc5, 0xf9, 0x6e, 0xc0], "vmovd xmm0, eax");
            assert_eq!(code[15], 0x90);
        }
        let bias = bias_code(0.5);
        assert_eq!(bias.len(), BIAS.bytes.len());
        assert_eq!(bias[..2], [0xc7, 0x05], "mov dword [rip+d], imm32");
        // The displacement counts from the end of the instruction, after the
        // four bytes of the value.
        let d = i32::from_le_bytes(bias[2..6].try_into().unwrap());
        assert_eq!((BIAS.at + 10) as i64 + i64::from(d), BIAS_KEPT as i64);
        assert_eq!(bias[6..10], 0.5f32.to_le_bytes());
        assert_eq!(bias[10..], [0x90, 0x90, 0x90]);
        // A negative bias is its bits, not a number cut short.
        assert_eq!(bias_code(-0.5)[6..10], (-0.5f32).to_le_bytes());
    }

    /// The bytes of the world's loading are the stores the replacement makes
    /// again, and the replacement stores the scale over the first of the
    /// four 1.0.
    #[test]
    fn the_world_is_loaded_with_the_scale_asked_for() {
        let b = WORLD.bytes;
        assert_eq!(b.len(), 45);
        assert_eq!(target(WORLD.at, b, 9), ONE);
        assert_eq!(target(WORLD.at, b, 17), SCALE_KEPT);
        // The immediates follow the displacements of the next three.
        assert_eq!(target(WORLD.at, b, 24) + 4, SCALE_KEPT + 0x10);
        assert_eq!(b[24..28], [0, 0, 0, 0]);
        assert_eq!(target(WORLD.at, b, 34) + 4, SCALE_KEPT + 0x18);
        assert_eq!(b[34..38], 10.0f32.to_le_bytes());
        assert_eq!(target(WORLD.at, b, 44) + 1, SCALE_KEPT + 0x38);
        assert_eq!(b[44], 0xc1);

        let c = world_code(0.35);
        assert_eq!(c.len(), b.len());
        assert_eq!(c[..3], [0x48, 0x8d, 0x05], "lea rax, [rip+d]");
        assert_eq!(target(WORLD.at, &c, 7), SCALE_KEPT);
        assert_eq!(c[7..12], b[..5], "the title's own vbroadcastss");
        assert_eq!(target(WORLD.at, &c, 16), ONE);
        assert_eq!(c[16..20], [0xc5, 0xf8, 0x11, 0x00], "vmovups [rax], xmm0");
        assert_eq!(c[20..22], [0xc7, 0x00], "mov dword [rax], imm32");
        assert_eq!(c[22..26], 0.35f32.to_le_bytes());
        assert_eq!(c[26..31], [0x48, 0x83, 0x60, 0x10, 0x00], "and qword [rax+10h], 0");
        assert_eq!(c[31..34], [0xc7, 0x40, 0x18], "mov dword [rax+18h], imm32");
        assert_eq!(c[34..38], 10.0f32.to_le_bytes());
        assert_eq!(c[38..42], [0x80, 0x60, 0x38, 0xc1], "and byte [rax+38h], 0c1h");
        assert_eq!(c[42..], [0x90, 0x90, 0x90]);
    }

    #[cfg(windows)]
    #[test]
    fn a_site_is_written_only_over_its_bytes() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, VirtualAlloc, VirtualFree, VirtualProtect};
        // SAFETY: fresh memory of our own, read-only to code as the image's is.
        unsafe {
            let place = VirtualAlloc(std::ptr::null(), 0x1000, MEM_COMMIT | MEM_RESERVE, 0x40) as *mut u8;
            assert!(!place.is_null());
            let site = Site { at: 0x200, what: "test", bytes: SMALL.bytes };
            std::ptr::copy_nonoverlapping(site.bytes.as_ptr(), place.add(0x200), site.bytes.len());
            let mut old = 0;
            VirtualProtect(place.cast(), 0x1000, PAGE_EXECUTE_READ, &mut old);
            let code = small_code(2.5);
            assert_eq!(crate::resolution::write(place as usize, 0x1000, &site, &code), Patched::Done);
            assert_eq!(std::slice::from_raw_parts(place.add(0x200), 16), &code[..]);
            // Already changed: its bytes differ now, nothing is written again.
            assert_eq!(crate::resolution::write(place as usize, 0x1000, &site, &small_code(4.0)), Patched::Differs);
            assert_eq!(std::slice::from_raw_parts(place.add(0x200), 16), &code[..]);
            VirtualFree(place.cast(), 0, MEM_RELEASE);
        }
    }
}
