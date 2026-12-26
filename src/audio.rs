//! Procedural audio: every sound is synthesized in code as mono 16-bit PCM
//! and loaded through raylib's `LoadSoundFromWave`. No audio assets needed.

use std::ffi::c_void;

use raylib_sys as ffi;

const RATE: u32 = 22050;

fn load(data: &[i16]) -> ffi::Sound {
    let wave = ffi::Wave {
        frameCount: data.len() as u32,
        sampleRate: RATE,
        sampleSize: 16,
        channels: 1,
        data: data.as_ptr() as *mut c_void,
    };
    unsafe { ffi::LoadSoundFromWave(wave) }
}

/// Square wave tone with exponential decay, in samples.
fn tone(freq: f32, dur: f32, vol: f32) -> Vec<i16> {
    let n = (dur * RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let phase = (freq * t).fract();
        let wave = if phase < 0.5 { 1.0 } else { -1.0 };
        let attack = (t / 0.005).min(1.0);
        let env = attack * (-3.0 * t / dur.max(0.001)).exp();
        out.push((wave * vol * env * i16::MAX as f32) as i16);
    }
    out
}

/// Sine sweep from `f0` to `f1` over `dur`, decaying.
fn sweep(f0: f32, f1: f32, dur: f32, vol: f32) -> Vec<i16> {
    let n = (dur * RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let frac = t / dur;
        let freq = f0 + (f1 - f0) * frac;
        phase += freq / RATE as f32;
        let env = (-2.5 * frac).exp();
        out.push(((phase * std::f32::consts::TAU).sin() * vol * env * i16::MAX as f32) as i16);
    }
    out
}

/// Noise burst with decay, plus a short square blip for body.
fn noise_hit(dur: f32, vol: f32) -> Vec<i16> {
    let n = (dur * RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    let mut x: u32 = 0x1234_5678;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        let noise = ((x % 2001) as f32 / 1000.0 - 1.0) * vol;
        let blip = if (440.0 * t).fract() < 0.5 { 1.0 } else { -1.0 };
        let env = (-6.0 * t / dur.max(0.001)).exp();
        out.push(((noise + blip * vol * 0.4) * env * i16::MAX as f32) as i16);
    }
    out
}

/// Concatenate tones of equal duration into one arpeggio sound.
fn arpeggio(freqs: &[f32], note_dur: f32, vol: f32) -> Vec<i16> {
    let mut out = Vec::new();
    for &f in freqs {
        out.extend(tone(f, note_dur, vol));
    }
    out
}

/// 16-step chiptune loop at 140 BPM: square melody + square bass.
fn bgm_loop() -> Vec<i16> {
    let eighth = 60.0 / 140.0 / 2.0; // seconds per eighth note
    let melody = [
        329.63, 392.0, 523.25, 392.0, 440.0, 392.0, 329.63, 293.66, 329.63, 392.0, 440.0, 523.25,
        392.0, 329.63, 293.66, 329.63,
    ];
    // Bass plays a quarter note every two eighths.
    let bass = [130.81, 98.0, 110.0, 87.31, 130.81, 98.0, 87.31, 98.0];
    let total = (eighth * 16.0 * RATE as f32) as usize;
    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 / RATE as f32;
        let step = (t / eighth).floor() as usize % 16;
        let local = t - step as f32 * eighth;
        let m_phase = (melody[step] * local).fract();
        let m_wave = if m_phase < 0.5 { 1.0 } else { -1.0 };
        let m_env = (-2.0 * local / eighth).exp();
        let b_phase = (bass[step / 2] * local).fract();
        let b_wave = if b_phase < 0.5 { 1.0 } else { -1.0 };
        let b_env = (-1.5 * local / (eighth * 2.0)).exp();
        let v = m_wave * 0.32 * m_env + b_wave * 0.24 * b_env;
        out.push((v * i16::MAX as f32) as i16);
    }
    out
}

pub struct Audio {
    paddle: ffi::Sound,
    brick: ffi::Sound,
    powerup: ffi::Sound,
    life_lost: ffi::Sound,
    level_clear: ffi::Sound,
    game_over: ffi::Sound,
    win: ffi::Sound,
    bgm: ffi::Sound,
    muted: bool,
}

impl Audio {
    pub fn new() -> Self {
        unsafe {
            ffi::InitAudioDevice();
            ffi::SetMasterVolume(0.8);
        }
        let audio = Audio {
            paddle: load(&tone(220.0, 0.07, 0.5)),
            brick: load(&noise_hit(0.12, 0.5)),
            powerup: load(&arpeggio(&[523.25, 659.25, 783.99], 0.09, 0.45)),
            life_lost: load(&sweep(320.0, 90.0, 0.45, 0.55)),
            level_clear: load(&arpeggio(&[523.25, 659.25, 783.99, 1046.5], 0.12, 0.45)),
            game_over: load(&arpeggio(&[392.0, 329.63, 261.63], 0.18, 0.45)),
            win: load(&arpeggio(
                &[523.25, 659.25, 783.99, 1046.5, 1318.5],
                0.13,
                0.45,
            )),
            bgm: load(&bgm_loop()),
            muted: false,
        };
        unsafe { ffi::PlaySound(audio.bgm) };
        audio
    }

    /// Restart the BGM loop when it ends.
    pub fn tick(&self) {
        if !self.muted && !unsafe { ffi::IsSoundPlaying(self.bgm) } {
            unsafe { ffi::PlaySound(self.bgm) };
        }
    }

    fn play(&self, sound: ffi::Sound) {
        if !self.muted {
            unsafe { ffi::PlaySound(sound) };
        }
    }

    pub fn paddle(&self) {
        self.play(self.paddle);
    }
    pub fn brick(&self) {
        self.play(self.brick);
    }
    pub fn powerup(&self) {
        self.play(self.powerup);
    }
    pub fn life_lost(&self) {
        self.play(self.life_lost);
    }
    pub fn level_clear(&self) {
        self.play(self.level_clear);
    }
    pub fn game_over(&self) {
        self.play(self.game_over);
    }
    pub fn win(&self) {
        self.play(self.win);
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        unsafe { ffi::SetMasterVolume(if self.muted { 0.0 } else { 0.8 }) };
    }

    pub fn close(&self) {
        unsafe {
            ffi::UnloadSound(self.paddle);
            ffi::UnloadSound(self.brick);
            ffi::UnloadSound(self.powerup);
            ffi::UnloadSound(self.life_lost);
            ffi::UnloadSound(self.level_clear);
            ffi::UnloadSound(self.game_over);
            ffi::UnloadSound(self.win);
            ffi::UnloadSound(self.bgm);
            ffi::CloseAudioDevice();
        }
    }
}
