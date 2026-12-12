//! The alarm sound: a short bell melody, made here (no sound file to
//! ship), played by PipeWire's pw-play until it is stopped.

use gtk::{gio, glib};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

const RATE: u32 = 48_000;

/// Three rising bells and a rest, as 16-bit mono samples.
fn melody() -> Vec<i16> {
    let notes = [(0.0, 659.25), (0.22, 783.99), (0.44, 1046.5)];
    let len = (RATE as f64 * 1.8) as usize;
    (0..len)
        .map(|i| {
            let t = i as f64 / RATE as f64;
            let v: f64 = notes
                .iter()
                .filter(|(from, _)| t >= *from)
                .map(|(from, f)| {
                    let t = t - from;
                    // a bell: the overtones die out faster; 4 ms attack
                    // against a click
                    let tone = |k: f64, a: f64, d: f64| a * (-t * d).exp() * (std::f64::consts::TAU * f * k * t).sin();
                    (tone(1.0, 1.0, 4.0) + tone(2.0, 0.45, 7.0) + tone(3.01, 0.2, 11.0)) * (t / 0.004).min(1.0)
                })
                .sum();
            (v * 0.22 * i16::MAX as f64).clamp(i16::MIN as f64, i16::MAX as f64) as i16
        })
        .collect()
}

pub fn wav(samples: &[i16]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + size as usize);
    b.extend(b"RIFF");
    b.extend((36 + size).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    for v in [1u16, 1] {
        b.extend(v.to_le_bytes());
    }
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * 2).to_le_bytes());
    for v in [2u16, 16] {
        b.extend(v.to_le_bytes());
    }
    b.extend(b"data");
    b.extend(size.to_le_bytes());
    samples.iter().for_each(|s| b.extend(s.to_le_bytes()));
    b
}

fn file() -> std::io::Result<PathBuf> {
    let path = glib::user_cache_dir().join("splash-clock").join("alarm-1.wav");
    if !path.exists() {
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, wav(&melody()))?;
    }
    Ok(path)
}

/// Rings until it is dropped.
pub struct Bell(Rc<RefCell<Option<gio::Subprocess>>>);

impl Bell {
    pub fn ring() -> Bell {
        let bell = Bell(Rc::default());
        match file() {
            Ok(path) => play(Rc::downgrade(&bell.0), path),
            Err(e) => glib::g_warning!("splash-clock", "no alarm sound: {e}"),
        }
        bell
    }
}

impl Drop for Bell {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            p.force_exit();
        }
    }
}

/// Once, then again as long as the bell exists.
fn play(slot: std::rc::Weak<RefCell<Option<gio::Subprocess>>>, path: PathBuf) {
    let Some(s) = slot.upgrade() else { return };
    let argv = [std::ffi::OsStr::new("pw-play"), path.as_os_str()];
    match gio::Subprocess::newv(&argv, gio::SubprocessFlags::STDERR_SILENCE) {
        Ok(p) => {
            s.replace(Some(p.clone()));
            p.wait_check_async(gio::Cancellable::NONE, move |r| {
                // without a sound server it fails at once: do not spin
                if r.is_ok() {
                    play(slot, path);
                }
            });
        }
        Err(e) => glib::g_message!("splash-clock", "pw-play: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_valid_audible_wav() {
        let m = melody();
        let peak = m.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!((6_000..32_000).contains(&peak), "{peak}");
        // silent at both ends, so that it loops without a click
        assert!(m[0].unsigned_abs() < 50 && m.last().unwrap().unsigned_abs() < 400);
        let w = wav(&m);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize, w.len() - 8);
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, w.len() - 44);
    }
}
