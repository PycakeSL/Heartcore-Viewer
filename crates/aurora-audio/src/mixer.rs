// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llvieweraudio.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Volume channels and the real-time mixer.
//!
//! The channel model (master gain multiplied by a per-type secondary gain,
//! each forced to zero when muted) follows `audio_update_volume()` in
//! Firestorm's `indra/newview/llvieweraudio.cpp`.
//!
//! Portions derived from the Second Life / Firestorm viewer source code,
//! Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project,
//! originally LGPL 2.1, distributed here under GPL-3.0-or-later (NOTICE.md).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crossbeam_channel::{Receiver, Sender};

use crate::wind::{SharedWind, WindGen};

/// Internal mixing rate. Every source is converted to this rate (stereo,
/// interleaved f32) before it reaches the mixer; the output stage resamples
/// to the device rate when it differs.
pub const ENGINE_SAMPLE_RATE: u32 = 48_000;
/// The mixer works in interleaved stereo.
pub(crate) const ENGINE_CHANNELS: usize = 2;

/// Volume channels, matching the rows of Firestorm's audio volume floater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    /// "Main" (master). Scales every other channel.
    Master,
    /// "Interface" (UI sounds).
    Ui,
    /// "Ambient" (ambient / wind / looped world sounds).
    Ambient,
    /// "Sounds" (sound effects from objects).
    Sfx,
    /// "Music" (parcel music stream).
    Music,
    /// "Multimedia" (media-on-a-prim / parcel media audio).
    Media,
    /// "Voice" (voice chat).
    Voice,
}

impl Channel {
    /// All channels, master first.
    pub const ALL: [Channel; 7] = [
        Channel::Master,
        Channel::Ui,
        Channel::Ambient,
        Channel::Sfx,
        Channel::Music,
        Channel::Media,
        Channel::Voice,
    ];

    fn index(self) -> usize {
        self as usize
    }

    /// Bus index (everything except `Master`, which is not a bus).
    pub(crate) fn bus(self) -> Option<usize> {
        match self {
            Channel::Master => None,
            other => Some(other.index() - 1),
        }
    }
}

/// Number of mixing buses (every channel except master).
pub(crate) const NUM_BUSES: usize = 6;
pub(crate) const BUS_CHANNELS: [Channel; NUM_BUSES] = [
    Channel::Ui,
    Channel::Ambient,
    Channel::Sfx,
    Channel::Music,
    Channel::Media,
    Channel::Voice,
];

/// User settings of one volume channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelSettings {
    /// Linear volume, 0.0 ..= 1.0.
    pub volume: f32,
    /// Mute button.
    pub muted: bool,
    /// "Enabled" checkbox. A disabled channel is silent; a disabled
    /// `Music` channel additionally stops the network stream.
    pub enabled: bool,
}

impl Default for ChannelSettings {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
            enabled: true,
        }
    }
}

impl ChannelSettings {
    /// Gain contributed by this channel alone (0 when muted or disabled).
    pub fn effective_gain(&self) -> f32 {
        if self.muted || !self.enabled {
            0.0
        } else {
            sanitize_volume(self.volume)
        }
    }
}

pub(crate) fn sanitize_volume(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

/// Final linear gain of a bus: master * channel, as in
/// `music_volume = mute_volume * master_volume * AudioLevelMusic`.
pub(crate) fn bus_gain(master: ChannelSettings, channel: ChannelSettings) -> f32 {
    master.effective_gain() * channel.effective_gain()
}

struct ChannelSlot {
    volume: AtomicU32,
    muted: AtomicBool,
    enabled: AtomicBool,
}

impl ChannelSlot {
    fn new() -> Self {
        Self {
            volume: AtomicU32::new(1.0f32.to_bits()),
            muted: AtomicBool::new(false),
            enabled: AtomicBool::new(true),
        }
    }
}

/// Channel settings and wind targets shared between the API thread(s) and
/// the audio callback.
pub(crate) struct SharedParams {
    slots: [ChannelSlot; 7],
    pub(crate) wind: SharedWind,
}

impl SharedParams {
    pub(crate) fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| ChannelSlot::new()),
            wind: SharedWind::new(),
        }
    }

    pub(crate) fn set_volume(&self, ch: Channel, v: f32) {
        self.slots[ch.index()].volume.store(sanitize_volume(v).to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn set_muted(&self, ch: Channel, m: bool) {
        self.slots[ch.index()].muted.store(m, Ordering::Relaxed);
    }

    pub(crate) fn set_enabled(&self, ch: Channel, e: bool) {
        self.slots[ch.index()].enabled.store(e, Ordering::Relaxed);
    }

    pub(crate) fn get(&self, ch: Channel) -> ChannelSettings {
        let s = &self.slots[ch.index()];
        ChannelSettings {
            volume: f32::from_bits(s.volume.load(Ordering::Relaxed)),
            muted: s.muted.load(Ordering::Relaxed),
            enabled: s.enabled.load(Ordering::Relaxed),
        }
    }

    fn bus_target(&self, bus: Channel) -> f32 {
        bus_gain(self.get(Channel::Master), self.get(bus))
    }
}

/// Time constant of the gain smoother. ~15 ms removes zipper noise and clicks
/// while still feeling instantaneous on a slider.
const GAIN_SMOOTHING_SECS: f32 = 0.015;
/// Fade length used when a source starts, restarts after an underrun, or is
/// stopped (10 ms at 48 kHz).
const SOURCE_FADE_FRAMES: f32 = 480.0;

/// One-pole low-pass on the gain value, evaluated per frame.
#[derive(Debug, Clone)]
pub(crate) struct GainSmoother {
    current: f32,
    coef: f32,
}

impl GainSmoother {
    pub(crate) fn new(initial: f32, tau_secs: f32, rate: u32) -> Self {
        let coef = 1.0 - (-1.0 / (tau_secs * rate as f32)).exp();
        Self { current: initial, coef }
    }

    #[inline]
    pub(crate) fn next(&mut self, target: f32) -> f32 {
        let diff = target - self.current;
        // Snap the last -80 dB: f32 cannot represent the tail of the ramp.
        if diff.abs() < 1.0e-4 {
            self.current = target;
        } else {
            self.current += diff * self.coef;
        }
        self.current
    }

    /// The gain now.
    #[cfg(test)]
    fn value(&self) -> f32 {
        self.current
    }
}

/// A queue of interleaved stereo PCM at [`ENGINE_SAMPLE_RATE`], fed by a
/// producer thread (music decoder, voice, media) and drained by the mixer.
///
/// Implements simple jitter buffering: playback starts (or resumes after an
/// underrun) only once `prebuffer` samples are queued, and if more than
/// `max_latency` samples pile up the oldest ones are dropped.
pub(crate) struct PcmSource {
    bus: usize,
    cons: rtrb::Consumer<f32>,
    playing: bool,
    started: bool,
    prebuffer: usize,
    rebuffer: usize,
    max_latency: Option<usize>,
    kill: Option<Arc<AtomicBool>>,
    starved: Option<Arc<AtomicBool>>,
    #[cfg(test)]
    underruns: usize,
    fade: f32,
}

impl PcmSource {
    /// `prebuffer` / `max_latency` are in frames.
    pub(crate) fn new(
        channel: Channel,
        cons: rtrb::Consumer<f32>,
        prebuffer_frames: usize,
        max_latency_frames: Option<usize>,
        kill: Option<Arc<AtomicBool>>,
    ) -> Self {
        Self::new_with_rebuffer(channel, cons, prebuffer_frames, prebuffer_frames, max_latency_frames, kill, None)
    }

    /// Creates a source with a deeper resume threshold and an optional
    /// nonblocking starvation signal for its producer thread.
    pub(crate) fn new_with_rebuffer(
        channel: Channel,
        cons: rtrb::Consumer<f32>,
        prebuffer_frames: usize,
        rebuffer_frames: usize,
        max_latency_frames: Option<usize>,
        kill: Option<Arc<AtomicBool>>,
        starved: Option<Arc<AtomicBool>>,
    ) -> Self {
        Self {
            // Master is not a bus; route stray master sources to UI.
            bus: channel.bus().unwrap_or(0),
            cons,
            playing: false,
            started: false,
            prebuffer: prebuffer_frames * ENGINE_CHANNELS,
            rebuffer: rebuffer_frames * ENGINE_CHANNELS,
            max_latency: max_latency_frames.map(|f| f * ENGINE_CHANNELS),
            kill,
            starved,
            #[cfg(test)]
            underruns: 0,
            fade: 0.0,
        }
    }

    /// Mixes into `bus`. Returns `false` when the source is finished and can
    /// be removed.
    fn mix_into(&mut self, bus: &mut [f32], tmp: &mut Vec<f32>) -> bool {
        let killed = self.kill.as_ref().is_some_and(|k| k.load(Ordering::Relaxed));
        let abandoned = self.cons.is_abandoned();
        let want = bus.len();

        if killed {
            // Fade out what we have this block, then disappear.
            if self.playing {
                let n = self.read(want, tmp);
                let step = 1.0 / SOURCE_FADE_FRAMES;
                let frames = tmp[..n].as_chunks::<ENGINE_CHANNELS>().0;
                for (frame, out) in frames.iter().zip(bus.as_chunks_mut::<ENGINE_CHANNELS>().0) {
                    self.fade = (self.fade - step).max(0.0);
                    for (o, s) in out.iter_mut().zip(frame) {
                        *o += s * self.fade;
                    }
                }
            }
            return false;
        }

        let mut avail = self.cons.slots() & !1;
        if !self.playing {
            let threshold = if self.started { self.rebuffer } else { self.prebuffer };
            if avail >= threshold.max(ENGINE_CHANNELS) || (abandoned && avail > 0) {
                self.playing = true;
                self.started = true;
                self.fade = 0.0;
            } else {
                return !(abandoned && avail == 0);
            }
        }

        if let Some(max) = self.max_latency
            && avail > max
        {
            let drop = (avail - self.prebuffer) & !1;
            if let Ok(chunk) = self.cons.read_chunk(drop) {
                chunk.commit_all();
            }
            avail -= drop;
        }

        let n = self.read(want.min(avail), tmp);
        let step = 1.0 / SOURCE_FADE_FRAMES;
        let frames = tmp[..n].as_chunks::<ENGINE_CHANNELS>().0;
        for (frame, out) in frames.iter().zip(bus.as_chunks_mut::<ENGINE_CHANNELS>().0) {
            self.fade = (self.fade + step).min(1.0);
            for (o, s) in out.iter_mut().zip(frame) {
                *o += s * self.fade;
            }
        }
        if n < want {
            // Underruns only signal the producer; logging stays off the audio callback.
            if let Some(starved) = &self.starved {
                starved.store(true, Ordering::Relaxed);
            }
            #[cfg(test)]
            {
                self.underruns += 1;
            }
            self.playing = false;
        }
        !(abandoned && self.cons.is_empty())
    }

    #[cfg(test)]
    pub(crate) fn queued_samples(&self) -> usize {
        self.cons.slots()
    }

    fn read(&mut self, n: usize, tmp: &mut Vec<f32>) -> usize {
        if tmp.len() < n {
            tmp.resize(n, 0.0);
        }
        let (got, _) = self.cons.pop_partial_slice(&mut tmp[..n]);
        got.len() & !1
    }
}

/// A one-shot in-memory sound (see [`crate::SoundClip`]).
pub(crate) struct ClipVoice {
    bus: usize,
    data: Arc<[f32]>,
    pos: usize,
    gain: f32,
}

impl ClipVoice {
    pub(crate) fn new(channel: Channel, data: Arc<[f32]>, gain: f32) -> Self {
        Self {
            bus: channel.bus().unwrap_or(0),
            data,
            pos: 0,
            gain: sanitize_volume(gain),
        }
    }

    /// Plays from sample `pos` (a rotated clip's start).
    pub(crate) fn starting_at(mut self, pos: usize) -> Self {
        self.pos = pos.min(self.data.len()) & !1;
        self
    }

    fn mix_into(&mut self, bus: &mut [f32]) -> bool {
        let remaining = &self.data[self.pos.min(self.data.len())..];
        let n = remaining.len().min(bus.len());
        for (o, s) in bus[..n].iter_mut().zip(&remaining[..n]) {
            *o += s * self.gain;
        }
        self.pos += n;
        self.pos < self.data.len()
    }
}

/// Occlusion of a world voice by the time a new value is reached: the
/// filter and the gain glide there with this time constant, so that walking
/// past a doorway opens the sound up over about a tenth of a second. The
/// first value a voice receives before it has played anything applies at
/// once: a sound starting behind a wall starts muffled. The first value of
/// a voice already playing, measured once it started, glides there faster.
const OCCLUSION_SMOOTHING_SECS: f32 = 0.08;
const OCCLUSION_FIRST_SECS: f32 = 0.015;
/// Cut-off of the low-pass for one blocking layer (occlusion 0.5) and for
/// two or more (occlusion 1).
const OCCLUSION_CUTOFF_ONE: f32 = 1_000.0;
const OCCLUSION_CUTOFF_FULL: f32 = 600.0;
/// Where the cut-off starts from: above what the ear hears, so that a slight
/// occlusion (one ray of three grazing an edge) is a slight dulling.
const OCCLUSION_CUTOFF_OPEN: f32 = 22_000.0;
/// Gain cut at occlusion 1 (-6 dB a layer).
const OCCLUSION_GAIN_DB: f32 = -12.0;
/// Below this occlusion the filter fades into a plain pass-through.
const OCCLUSION_FADE_IN: f32 = 0.05;
/// Filter states this small are zero: no denormals through a long silence.
const DENORMAL: f32 = 1.0e-20;

/// Low-pass cut-off for an occlusion amount (0 clear, 0.5 one layer, 1 two
/// or more), interpolated on a log scale.
pub(crate) fn occlusion_cutoff(amount: f32) -> f32 {
    let a = amount.clamp(0.0, 1.0);
    let lerp_log = |from: f32, to: f32, t: f32| (from.ln() + (to.ln() - from.ln()) * t).exp();
    if a <= 0.5 {
        lerp_log(OCCLUSION_CUTOFF_OPEN, OCCLUSION_CUTOFF_ONE, a * 2.0)
    } else {
        lerp_log(OCCLUSION_CUTOFF_ONE, OCCLUSION_CUTOFF_FULL, (a - 0.5) * 2.0)
    }
}

/// Linear gain for an occlusion amount.
pub(crate) fn occlusion_gain(amount: f32) -> f32 {
    10f32.powf(OCCLUSION_GAIN_DB * amount.clamp(0.0, 1.0) / 20.0)
}

/// Coefficient of the one-pole low-pass `y += c (x - y)` for an occlusion
/// amount: exactly 1 (the input unchanged) at 0.
pub(crate) fn occlusion_coef(amount: f32, rate: u32) -> f32 {
    let a = amount.clamp(0.0, 1.0);
    let c = 1.0 - (-std::f32::consts::TAU * occlusion_cutoff(a) / rate as f32).exp();
    1.0 - (1.0 - c) * (a / OCCLUSION_FADE_IN).min(1.0)
}

/// The occlusion's filter coefficient and gain over one buffer, ramped from
/// their start values to their end values, one frame at a time.
struct OcclusionRamp {
    filtered: bool,
    c: f32,
    dc: f32,
    og: f32,
    dg: f32,
}

impl OcclusionRamp {
    /// The next mono sample through the two low-passes `y` and the gain cut.
    #[inline(always)]
    fn apply(&mut self, m: f32, y: &mut [f32; 2]) -> f32 {
        let [y1, y2] = y;
        if self.filtered {
            self.c += self.dc;
            self.og += self.dg;
            *y1 += self.c * (m - *y1);
            *y2 += self.c * (*y1 - *y2);
            if y1.abs() < DENORMAL {
                *y1 = 0.0;
            }
            if y2.abs() < DENORMAL {
                *y2 = 0.0;
            }
            *y2 * self.og
        } else {
            // (the states follow the input: filtering resumes without a step)
            *y1 = m;
            *y2 = m;
            m
        }
    }
}

/// A sound placed in the world: played mono (both channels averaged) with
/// per-side gains set by the caller (distance and direction), looped or
/// not, stopped by id. Gain changes ramp over one buffer (no clicks).
///
/// Behind walls (the viewer's `sound_occlusion`), the mono signal goes
/// through two one-pole low-passes in a row (12 dB an octave) and a gain
/// cut before the panning; both glide to their new values.
///
/// The Doppler shift plays the clip faster or slower: the read position
/// moves by `rate` frames per output frame, between two frames read by
/// linear interpolation, the rate gliding to its target over a buffer. At
/// rate 1 from the start (the default) it reads frame after frame, bit for
/// bit as without it.
pub(crate) struct WorldVoice {
    pub(crate) id: u64,
    bus: usize,
    data: Arc<[f32]>,
    pos: usize,
    /// Fraction of a frame past `pos` (0 while the rate stayed 1).
    frac: f32,
    /// Current and target playback rates (the Doppler shift; 1 unshifted).
    rate: f32,
    rate_target: f32,
    looped: bool,
    /// Current and target (left, right) gains.
    gain: (f32, f32),
    target: (f32, f32),
    /// Fading out before removal.
    stopping: bool,
    /// Current and target occlusion (0 clear .. 1).
    occlusion: f32,
    occlusion_target: f32,
    /// States of the two low-passes.
    lowpass: [f32; 2],
    /// Nothing mixed yet.
    fresh: bool,
    /// No occlusion received yet, then gliding to the first one.
    unmeasured: bool,
    first_glide: bool,
}

impl WorldVoice {
    pub(crate) fn new(id: u64, channel: Channel, data: Arc<[f32]>, looped: bool, gain: (f32, f32)) -> Self {
        let g = (sanitize_volume(gain.0), sanitize_volume(gain.1));
        Self {
            id,
            bus: channel.bus().unwrap_or(0),
            data,
            pos: 0,
            frac: 0.0,
            rate: 1.0,
            rate_target: 1.0,
            looped,
            gain: g,
            target: g,
            stopping: false,
            occlusion: 0.0,
            occlusion_target: 0.0,
            lowpass: [0.0; 2],
            fresh: true,
            unmeasured: true,
            first_glide: false,
        }
    }

    /// New playback rate (the Doppler shift, [`MIN_RATE`]..[`MAX_RATE`]):
    /// glided to over a buffer, at once before the voice played.
    fn set_rate(&mut self, rate: f32) {
        let r = if rate.is_finite() { rate.clamp(MIN_RATE, MAX_RATE) } else { 1.0 };
        self.rate_target = r;
        if self.fresh {
            self.rate = r;
        }
    }

    /// The mono sample at the read position: between this frame and the
    /// next one (linear), this frame itself while no fraction is left.
    #[inline(always)]
    fn mono_at(&self, len: usize) -> f32 {
        let a = (self.data[self.pos] + self.data[self.pos + 1]) * 0.5;
        if self.frac == 0.0 {
            return a;
        }
        let next = if self.pos + 3 < len {
            self.pos + 2
        } else if self.looped {
            0
        } else {
            self.pos
        };
        let b = (self.data[next] + self.data[next + 1]) * 0.5;
        a + (b - a) * self.frac
    }

    /// Moves the read position on by `rate` frames.
    #[inline(always)]
    fn advance(&mut self, rate: f32) {
        if rate == 1.0 && self.frac == 0.0 {
            self.pos += 2;
            return;
        }
        let step = self.frac + rate;
        let whole = step as usize;
        self.frac = step - whole as f32;
        self.pos += 2 * whole;
    }

    /// Plays from sample `pos` (a rotated clip's start); a looping voice
    /// wraps round to the beginning as usual.
    pub(crate) fn starting_at(mut self, pos: usize) -> Self {
        self.pos = pos.min(self.data.len()) & !1;
        self
    }

    fn set_occlusion(&mut self, amount: f32) {
        let a = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.0 };
        self.occlusion_target = a;
        if self.fresh {
            self.occlusion = a;
        } else if self.unmeasured {
            self.first_glide = true;
        }
        self.unmeasured = false;
    }

    /// New (left, right) gains.
    fn set_gain(&mut self, g: (f32, f32)) {
        self.target = (sanitize_volume(g.0), sanitize_volume(g.1));
    }

    /// Mixes one buffer into `bus`. Returns `false` when the voice is done.
    fn mix_into(&mut self, bus: &mut [f32]) -> bool {
        let frames = bus.len() / 2;
        let len = self.data.len() & !1;
        if len == 0 || frames == 0 {
            return !self.stopping && len > 0;
        }
        self.fresh = false;
        let target = if self.stopping { (0.0, 0.0) } else { self.target };
        let (dl, dr) = ((target.0 - self.gain.0) / frames as f32, (target.1 - self.gain.1) / frames as f32);
        let (mut gl, mut gr) = self.gain;
        // the occlusion's glide over this buffer, its filter coefficient
        // and gain ramped from the start value to the end value
        let from = self.occlusion;
        let diff = self.occlusion_target - from;
        let tau = if self.first_glide {
            OCCLUSION_FIRST_SECS
        } else {
            OCCLUSION_SMOOTHING_SECS
        };
        let to = if diff.abs() < 1.0e-4 {
            self.first_glide = false;
            self.occlusion_target
        } else {
            from + diff * (1.0 - (-(frames as f32) / (tau * ENGINE_SAMPLE_RATE as f32)).exp())
        };
        self.occlusion = to;
        let (c0, c1) = (occlusion_coef(from, ENGINE_SAMPLE_RATE), occlusion_coef(to, ENGINE_SAMPLE_RATE));
        let (o0, o1) = (occlusion_gain(from), occlusion_gain(to));
        let mut ramp = OcclusionRamp {
            filtered: from > 0.0 || to > 0.0,
            c: c0,
            dc: (c1 - c0) / frames as f32,
            og: o0,
            dg: (o1 - o0) / frames as f32,
        };
        let mut lowpass = self.lowpass;
        // the Doppler rate's glide over this buffer
        let mut rate = self.rate;
        let rate_step = (self.rate_target - self.rate) / frames as f32;
        self.rate = self.rate_target;
        for f in 0..frames {
            if self.pos + 1 >= len {
                if !self.looped {
                    break;
                }
                self.pos %= len;
            }
            let m = ramp.apply(self.mono_at(len), &mut lowpass);
            gl += dl;
            gr += dr;
            bus[2 * f] += m * gl;
            bus[2 * f + 1] += m * gr;
            rate += rate_step;
            self.advance(rate);
        }
        self.lowpass = lowpass;
        self.gain = target;
        !self.stopping && (self.looped || self.pos + 1 < len)
    }
}

/// Bounds of a world voice's playback rate (the Doppler shift): an octave
/// down or up at most, so that a glitch in a velocity (an object warped
/// across the region) never sends a sound out of hearing.
pub const MIN_RATE: f32 = 0.5;
pub const MAX_RATE: f32 = 2.0;

pub(crate) enum Command {
    AddPcm(Box<PcmSource>),
    PlayClip(ClipVoice),
    PlayWorld(WorldVoice),
    /// New (left, right) gains of a world voice.
    WorldGain(u64, (f32, f32)),
    /// New occlusion of a world voice (0 clear .. 1 behind two walls or more).
    WorldOcclusion(u64, f32),
    /// New playback rate of a world voice (the Doppler shift).
    WorldRate(u64, f32),
    /// Fade a world voice out and drop it.
    StopWorld(u64),
}

/// Upper bound on simultaneous world voices (extra requests are dropped).
const MAX_WORLD: usize = crate::MAX_WORLD_VOICES;

/// Upper bound on simultaneous one-shot clips (extra requests are dropped).
const MAX_CLIPS: usize = 64;

/// The mixer, owned by the audio callback.
pub(crate) struct Mixer {
    params: Arc<SharedParams>,
    cmd_rx: Receiver<Command>,
    pcm: Vec<PcmSource>,
    clips: Vec<ClipVoice>,
    world: Vec<WorldVoice>,
    /// The ambient wind noise, always present, silent unless the viewer
    /// sets a gain.
    wind: WindGen,
    buses: [Vec<f32>; NUM_BUSES],
    smoothers: [GainSmoother; NUM_BUSES],
    tmp: Vec<f32>,
    /// World plays dropped at the voice cap, by id: the engine hands them
    /// to the caller, who must not keep believing those voices play.
    dropped_tx: Sender<u64>,
}

impl Mixer {
    pub(crate) fn new(params: Arc<SharedParams>, cmd_rx: Receiver<Command>, dropped_tx: Sender<u64>) -> Self {
        let smoothers =
            std::array::from_fn(|i| GainSmoother::new(params.bus_target(BUS_CHANNELS[i]), GAIN_SMOOTHING_SECS, ENGINE_SAMPLE_RATE));
        Self {
            params,
            cmd_rx,
            pcm: Vec::with_capacity(16),
            clips: Vec::with_capacity(MAX_CLIPS),
            world: Vec::with_capacity(MAX_WORLD),
            wind: WindGen::new(ENGINE_SAMPLE_RATE),
            buses: std::array::from_fn(|_| Vec::with_capacity(4096)),
            smoothers,
            tmp: Vec::with_capacity(4096),
            dropped_tx,
        }
    }

    /// Renders interleaved stereo frames at [`ENGINE_SAMPLE_RATE`] into `out`.
    #[cfg(test)]
    pub(crate) fn render(&mut self, out: &mut [f32]) {
        self.render_split(out, &mut [], false);
    }

    /// Renders the authoritative mix once, optionally separating the Voice
    /// bus into `voice_out` while keeping every source on this mix clock.
    pub(crate) fn render_split(&mut self, out: &mut [f32], voice_out: &mut [f32], separate_voice: bool) {
        for _ in 0..64 {
            match self.cmd_rx.try_recv() {
                Ok(Command::AddPcm(src)) => self.pcm.push(*src),
                Ok(Command::PlayClip(clip)) => {
                    if self.clips.len() < MAX_CLIPS {
                        self.clips.push(clip);
                    }
                }
                Ok(Command::PlayWorld(v)) => {
                    // a new sound with the same id replaces the old one
                    self.world.retain(|w| w.id != v.id);
                    // a voice fading out (stopping) leaves below in this
                    // same buffer, so it holds no slot against a play
                    // drained after its stop (a loop restarting at a
                    // crossing, while the mixer is full)
                    if self.world.iter().filter(|w| !w.stopping).count() < MAX_WORLD {
                        self.world.push(v);
                    } else {
                        // past the cap the play never sounds: tell the
                        // caller, who must not keep believing it plays
                        let _ = self.dropped_tx.try_send(v.id);
                    }
                }
                Ok(Command::WorldGain(id, g)) => {
                    if let Some(w) = self.world.iter_mut().find(|w| w.id == id) {
                        w.set_gain(g);
                    }
                }
                Ok(Command::WorldOcclusion(id, amount)) => {
                    if let Some(w) = self.world.iter_mut().find(|w| w.id == id) {
                        w.set_occlusion(amount);
                    }
                }
                Ok(Command::WorldRate(id, rate)) => {
                    if let Some(w) = self.world.iter_mut().find(|w| w.id == id) {
                        w.set_rate(rate);
                    }
                }
                Ok(Command::StopWorld(id)) => {
                    for w in self.world.iter_mut().filter(|w| w.id == id) {
                        w.stopping = true;
                    }
                }
                Err(_) => break,
            }
        }
        let len = out.len() & !1;
        // A voice buffer shorter than the mix (a caller's mistake) keeps the
        // voice in the main mix rather than stopping the audio thread.
        debug_assert!(!separate_voice || voice_out.len() >= len, "voice buffer shorter than the mix");
        let separate_voice = separate_voice && voice_out.len() >= len;
        for bus in &mut self.buses {
            bus.clear();
            bus.resize(len, 0.0);
        }
        let buses = &mut self.buses;
        let tmp = &mut self.tmp;
        self.pcm.retain_mut(|s| s.mix_into(&mut buses[s.bus], tmp));
        self.clips.retain_mut(|c| c.mix_into(&mut buses[c.bus]));
        self.world.retain_mut(|w| w.mix_into(&mut buses[w.bus]));
        // The wind sits on the Ambient channel (master * AudioLevelAmbient,
        // as the Legacy Viewer's mMaxWindGain).
        if let Some(bus) = Channel::Ambient.bus() {
            self.wind.mix_into(self.params.wind.get(), &mut buses[bus]);
        }

        let targets: [f32; NUM_BUSES] = std::array::from_fn(|i| self.params.bus_target(BUS_CHANNELS[i]));

        for (f, frame) in out[..len].as_chunks_mut::<ENGINE_CHANNELS>().0.iter_mut().enumerate() {
            let mut l = 0.0f32;
            let mut r = 0.0f32;
            for (i, ((smoother, bus), &target)) in self.smoothers.iter_mut().zip(&self.buses).zip(&targets).enumerate() {
                let g = smoother.next(target);
                if separate_voice && Some(i) == Channel::Voice.bus() {
                    voice_out[2 * f] = (bus[2 * f] * g).clamp(-1.0, 1.0);
                    voice_out[2 * f + 1] = (bus[2 * f + 1] * g).clamp(-1.0, 1.0);
                } else {
                    l += bus[2 * f] * g;
                    r += bus[2 * f + 1] * g;
                }
            }
            frame[0] = l.clamp(-1.0, 1.0);
            frame[1] = r.clamp(-1.0, 1.0);
        }
        for s in &mut out[len..] {
            *s = 0.0;
        }
    }

    #[cfg(test)]
    pub(crate) fn source_count(&self) -> usize {
        self.pcm.len() + self.clips.len() + self.world.len()
    }

    #[cfg(test)]
    fn bus_gain_now(&self, ch: Channel) -> f32 {
        ch.bus().map(|b| self.smoothers[b].value()).unwrap_or(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::{Sender, unbounded};

    fn mixer() -> (Mixer, Arc<SharedParams>, Sender<Command>) {
        let params = Arc::new(SharedParams::new());
        let (tx, rx) = unbounded();
        let (dropped_tx, _dropped_rx) = crossbeam_channel::bounded(1);
        (Mixer::new(params.clone(), rx, dropped_tx), params, tx)
    }

    fn settle(m: &mut Mixer) {
        let mut buf = vec![0.0; 48_000];
        m.render(&mut buf);
    }

    #[test]
    fn split_render_keeps_one_mix_clock_and_routes_the_voice_bus_separately() {
        let (mut m, _params, tx) = mixer();
        let (mut producer, consumer) = rtrb::RingBuffer::new(4_096);
        producer.push_entire_slice(&vec![0.5f32; 4_096]).expect("voice samples");
        tx.send(Command::AddPcm(Box::new(PcmSource::new(Channel::Voice, consumer, 0, None, None))))
            .expect("voice source");
        tx.send(Command::PlayClip(ClipVoice::new(Channel::Sfx, vec![0.25f32; 4_096].into(), 1.0)))
            .expect("world sound");

        let mut main = vec![0.0; 2_048];
        let mut voice = vec![0.0; 2_048];
        m.render_split(&mut main, &mut voice, true);
        assert!(main[1_000..].iter().all(|sample| (*sample - 0.25).abs() < 0.02));
        assert!(voice[1_000..].iter().all(|sample| (*sample - 0.5).abs() < 0.02));

        let (mut same, _params, tx) = mixer();
        let (mut producer, consumer) = rtrb::RingBuffer::new(4_096);
        producer.push_entire_slice(&vec![0.5f32; 4_096]).expect("voice samples");
        tx.send(Command::AddPcm(Box::new(PcmSource::new(Channel::Voice, consumer, 0, None, None))))
            .expect("voice source");
        let mut combined = vec![0.0; 2_048];
        same.render(&mut combined);
        assert!(combined[1_000..].iter().all(|sample| (*sample - 0.5).abs() < 0.02));
    }

    #[test]
    fn world_voices_loop_pan_and_stop() {
        let (mut m, _p, tx) = mixer();
        settle(&mut m);
        // 0.1 s of a constant signal, looped, fully left
        let data: Arc<[f32]> = vec![0.5f32; 9_600].into();
        tx.send(Command::PlayWorld(WorldVoice::new(7, Channel::Sfx, data.clone(), true, (1.0, 0.0))))
            .unwrap();
        let mut buf = vec![0.0; 48_000];
        m.render(&mut buf);
        assert_eq!(m.source_count(), 1, "looped voice still playing after 0.5 s");
        let (l, r) = (buf[47_998], buf[47_999]);
        assert!(l > 0.1 && r.abs() < 1e-4, "left only: {l} {r}");
        // moved to the right
        tx.send(Command::WorldGain(7, (0.0, 1.0))).unwrap();
        m.render(&mut buf);
        assert!(buf[47_998].abs() < 1e-4 && buf[47_999] > 0.1);
        // stopped: fades out and goes away
        tx.send(Command::StopWorld(7)).unwrap();
        m.render(&mut buf);
        assert_eq!(m.source_count(), 0);
        // a one-shot world voice ends on its own
        tx.send(Command::PlayWorld(WorldVoice::new(8, Channel::Sfx, data, false, (0.7, 0.7))))
            .unwrap();
        m.render(&mut buf);
        assert_eq!(m.source_count(), 0);
    }

    #[test]
    fn occlusion_curve_goes_from_clear_to_muffled() {
        assert_eq!(occlusion_coef(0.0, ENGINE_SAMPLE_RATE), 1.0, "clear: the input unchanged");
        assert!((occlusion_cutoff(0.5) - 1_000.0).abs() < 1.0);
        assert!((occlusion_cutoff(1.0) - 600.0).abs() < 1.0);
        assert!((20.0 * occlusion_gain(0.5).log10() + 6.0).abs() < 0.01, "one layer: -6 dB");
        assert!((20.0 * occlusion_gain(1.0).log10() + 12.0).abs() < 0.01);
        let (mut cut, mut coef, mut gain) = (f32::MAX, 1.0, 1.0);
        for i in 1..=100 {
            let a = i as f32 / 100.0;
            let (k, c, g) = (occlusion_cutoff(a), occlusion_coef(a, ENGINE_SAMPLE_RATE), occlusion_gain(a));
            assert!(k < cut && c < coef && g < gain, "monotonic at {a}");
            assert!(c > 0.0 && c <= 1.0);
            (cut, coef, gain) = (k, c, g);
        }
        // out of range and garbage stay in range
        assert_eq!(occlusion_coef(-1.0, ENGINE_SAMPLE_RATE), 1.0);
        assert_eq!(occlusion_gain(7.0), occlusion_gain(1.0));
    }

    /// RMS of the left channel of `buf` from frame `from`.
    fn rms(buf: &[f32], from: usize) -> f32 {
        let left: Vec<f32> = buf.as_chunks::<2>().0[from..].iter().map(|f| f[0]).collect();
        (left.iter().map(|v| v * v).sum::<f32>() / left.len() as f32).sqrt()
    }

    fn occluded_render(data: &Arc<[f32]>, occlusion: Option<f32>) -> Vec<f32> {
        let (mut m, _p, tx) = mixer();
        tx.send(Command::PlayWorld(WorldVoice::new(1, Channel::Sfx, data.clone(), true, (1.0, 1.0))))
            .unwrap();
        if let Some(a) = occlusion {
            tx.send(Command::WorldOcclusion(1, a)).unwrap();
        }
        let mut buf = vec![0.0; 9_600];
        m.render(&mut buf);
        buf
    }

    /// A looping voice started part-way through shared samples (a rotated
    /// clip, the rain's speakers) renders exactly as the rotated copy it
    /// replaces did, wrapping round included.
    #[test]
    fn looping_voice_started_at_an_offset_matches_a_rotated_copy() {
        let data: Arc<[f32]> = (0..4_800).map(|i| ((i * 37) % 101) as f32 / 101.0 - 0.5).collect();
        let start = 1_234 * 2;
        let copy: Arc<[f32]> = data[start..].iter().chain(&data[..start]).copied().collect();
        let render = |voice: WorldVoice| {
            let (mut m, _p, tx) = mixer();
            tx.send(Command::PlayWorld(voice)).unwrap();
            let mut buf = vec![0.0; 9_600];
            m.render(&mut buf);
            buf
        };
        let shared = render(WorldVoice::new(1, Channel::Sfx, data.clone(), true, (1.0, 1.0)).starting_at(start));
        assert_eq!(shared, render(WorldVoice::new(1, Channel::Sfx, copy, true, (1.0, 1.0))));
        let clip = crate::SoundClip {
            samples: data.clone(),
            start: 0,
        };
        let rotated = clip.rotated(0.5).rotated(0.75);
        assert!(Arc::ptr_eq(&rotated.samples, &data), "rotating shares the samples");
        assert_eq!(rotated.start, (1_200 + 1_800) % 2_400 * 2);
    }

    #[test]
    fn occluded_voice_loses_its_highs_and_some_level() {
        // a tone at the Nyquist frequency and one at 100 Hz
        let high: Arc<[f32]> = (0..9_600).map(|i| if (i / 2) % 2 == 0 { 0.5 } else { -0.5 }).collect();
        let low: Arc<[f32]> = (0..96_000)
            .map(|i| 0.5 * ((i / 2) as f32 * 100.0 * std::f32::consts::TAU / 48_000.0).sin())
            .collect();
        let clear = occluded_render(&low, None);
        assert_eq!(clear, occluded_render(&low, Some(0.0)), "occlusion 0 is the plain path");
        let open = rms(&clear, 2_400);
        let muffled = rms(&occluded_render(&low, Some(1.0)), 2_400);
        // -12 dB, the low tone itself barely filtered
        assert!((muffled / open - occlusion_gain(1.0)).abs() < 0.02, "{muffled} / {open}");
        let high_open = rms(&occluded_render(&high, None), 2_400);
        let high_muffled = rms(&occluded_render(&high, Some(0.5)), 2_400);
        assert!(high_muffled < high_open * 0.01, "highs gone: {high_muffled} / {high_open}");
        // the first value of a voice that has not played applies at once
        let first = occluded_render(&high, Some(1.0));
        assert!(rms(&first, 0) < high_open * 0.01);
    }

    #[test]
    fn occlusion_changes_glide_without_clicks() {
        let (mut m, _p, tx) = mixer();
        let data: Arc<[f32]> = vec![0.5f32; 9_600].into();
        tx.send(Command::PlayWorld(WorldVoice::new(3, Channel::Sfx, data, true, (1.0, 1.0))))
            .unwrap();
        let mut buf = vec![0.0; 960];
        m.render(&mut buf);
        tx.send(Command::WorldOcclusion(3, 1.0)).unwrap();
        let mut out = Vec::new();
        for _ in 0..100 {
            m.render(&mut buf);
            out.extend(buf.as_chunks::<2>().0.iter().map(|f| f[0]));
        }
        let max_step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        assert!(max_step < 0.001, "max step {max_step}");
        assert!(out[0] > 0.45, "glides from where it was: {}", out[0]);
        let end = *out.last().unwrap();
        assert!((end - 0.5 * occlusion_gain(1.0)).abs() < 1e-3, "settles: {end}");
        // and back open, to the exact input
        tx.send(Command::WorldOcclusion(3, 0.0)).unwrap();
        for _ in 0..200 {
            m.render(&mut buf);
        }
        assert_eq!(buf[0], 0.5);
        assert!(m.world[0].occlusion == 0.0);
    }

    #[test]
    fn occlusion_filter_never_leaves_denormals_in_silence() {
        let (mut m, _p, tx) = mixer();
        // one click, then two seconds of silence, looped
        let mut pcm = vec![0.0f32; 192_000];
        pcm[0] = 1.0;
        pcm[1] = 1.0;
        tx.send(Command::PlayWorld(WorldVoice::new(4, Channel::Sfx, pcm.into(), true, (1.0, 1.0))))
            .unwrap();
        tx.send(Command::WorldOcclusion(4, 1.0)).unwrap();
        let mut buf = vec![0.0; 48_000];
        for _ in 0..3 {
            m.render(&mut buf);
            for s in m.world[0].lowpass {
                assert!(s == 0.0 || s.is_normal(), "state {s:e}");
            }
            assert!(buf.iter().all(|s| *s == 0.0 || s.is_normal()));
        }
        assert_eq!(m.world[0].lowpass, [0.0; 2]);
    }

    #[test]
    fn effective_gain_rules() {
        let s = ChannelSettings {
            volume: 0.5,
            muted: false,
            enabled: true,
        };
        assert_eq!(s.effective_gain(), 0.5);
        assert_eq!(ChannelSettings { muted: true, ..s }.effective_gain(), 0.0);
        assert_eq!(ChannelSettings { enabled: false, ..s }.effective_gain(), 0.0);
        assert_eq!(ChannelSettings { volume: 3.0, ..s }.effective_gain(), 1.0);
        assert_eq!(ChannelSettings { volume: f32::NAN, ..s }.effective_gain(), 0.0);
    }

    #[test]
    fn master_scales_every_bus() {
        let master = ChannelSettings {
            volume: 0.5,
            ..Default::default()
        };
        let music = ChannelSettings {
            volume: 0.4,
            ..Default::default()
        };
        assert!((bus_gain(master, music) - 0.2).abs() < 1e-6);
        let muted_master = ChannelSettings { muted: true, ..master };
        assert_eq!(bus_gain(muted_master, music), 0.0);
    }

    #[test]
    fn smoother_is_click_free_and_converges() {
        let mut s = GainSmoother::new(0.0, GAIN_SMOOTHING_SECS, ENGINE_SAMPLE_RATE);
        let mut prev = 0.0;
        let mut max_step = 0.0f32;
        for _ in 0..48_000 {
            let v = s.next(1.0);
            max_step = max_step.max((v - prev).abs());
            prev = v;
        }
        // A hard 0 -> 1 jump becomes a ramp: no single-frame step above 1/500.
        assert!(max_step < 0.002, "max step {max_step}");
        assert!((prev - 1.0).abs() < 1e-5);
    }

    #[test]
    fn clip_follows_channel_and_master_volume() {
        let (mut m, params, tx) = mixer();
        params.set_volume(Channel::Master, 0.5);
        params.set_volume(Channel::Ui, 0.5);
        settle(&mut m);
        let data: Arc<[f32]> = vec![1.0f32; 2000].into();
        tx.send(Command::PlayClip(ClipVoice::new(Channel::Ui, data, 1.0))).unwrap();
        let mut out = vec![0.0; 1000];
        m.render(&mut out);
        assert!(out.iter().all(|&v| (v - 0.25).abs() < 1e-3), "{:?}", &out[..4]);
        assert!((m.bus_gain_now(Channel::Ui) - 0.25).abs() < 1e-4);
        // Clip ends after 2000 samples.
        m.render(&mut out);
        assert_eq!(m.source_count(), 0);
    }

    #[test]
    fn decoded_clip_edges_stay_smooth_in_ui_world_and_looped_playback() {
        let clip = crate::SoundClip::decode(&crate::decode::tests::wav_bytes(48_000, 1, &[16_384; 512])).unwrap();
        for mode in 0..3 {
            let (mut m, _params, tx) = mixer();
            settle(&mut m);
            let command = match mode {
                0 => Command::PlayClip(ClipVoice::new(Channel::Ui, clip.samples.clone(), 1.0)),
                _ => Command::PlayWorld(WorldVoice::new(1, Channel::Sfx, clip.samples.clone(), mode == 2, (1.0, 1.0))),
            };
            tx.send(command).unwrap();
            let mut out = Vec::new();
            // Audio callback boundaries deliberately cut through the fades
            // and through loop wraps; the envelope belongs to the clip.
            for frames in [37, 191, 3, 1024, 500] {
                let mut block = vec![0.0; frames * 2];
                m.render(&mut block);
                out.extend(block);
            }
            assert_eq!(out[0], 0.0, "start in mode {mode}");
            assert_eq!(out[2 * 511], 0.0, "end in mode {mode}");
            assert_eq!(out[2 * 512], 0.0, "wrap/silence in mode {mode}");
            let step = out
                .as_chunks::<2>()
                .0
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]).abs())
                .fold(0.0f32, f32::max);
            assert!(step < 0.01, "step {step} in mode {mode}");
            assert_eq!(m.source_count(), usize::from(mode == 2));
        }
    }

    #[test]
    fn mute_and_disable_silence_a_bus() {
        let (mut m, params, tx) = mixer();
        let data: Arc<[f32]> = vec![0.5f32; 96_000].into();
        tx.send(Command::PlayClip(ClipVoice::new(Channel::Sfx, data, 1.0))).unwrap();
        params.set_muted(Channel::Sfx, true);
        settle(&mut m);
        let mut out = vec![0.0; 256];
        m.render(&mut out);
        assert!(out.iter().all(|v| v.abs() < 1e-4));
        params.set_muted(Channel::Sfx, false);
        params.set_enabled(Channel::Master, false);
        settle(&mut m);
        m.render(&mut out);
        assert!(out.iter().all(|v| v.abs() < 1e-4));
    }

    #[test]
    fn wind_plays_on_the_ambient_channel() {
        let (mut m, params, _tx) = mixer();
        params.wind.set(crate::WindTarget::from_wind([-20.0, 0.0, 0.0], 1.0));
        let mut out = vec![0.0; 48_000];
        m.render(&mut out);
        assert!(out[24_000..].iter().any(|v| v.abs() > 1e-3), "wind heard");
        params.set_muted(Channel::Ambient, true);
        settle(&mut m);
        m.render(&mut out);
        assert!(out.iter().all(|v| v.abs() < 1e-4), "muted with Ambient");
        assert_eq!(m.source_count(), 0, "the wind is not a source");
    }

    #[test]
    fn volume_change_is_ramped() {
        let (mut m, params, tx) = mixer();
        let data: Arc<[f32]> = vec![1.0f32; 200_000].into();
        tx.send(Command::PlayClip(ClipVoice::new(Channel::Music, data, 1.0))).unwrap();
        let mut out = vec![0.0; 2000];
        m.render(&mut out);
        params.set_volume(Channel::Music, 0.0);
        m.render(&mut out);
        // First frame after the change is still near full scale; it decays smoothly.
        assert!(out[0] > 0.9);
        let mut prev = out[0];
        for f in out.as_chunks::<2>().0 {
            assert!(prev - f[0] < 0.01);
            prev = f[0];
        }
    }

    #[test]
    fn jitter_buffer_waits_for_prebuffer_then_plays() {
        let (mut m, _params, tx) = mixer();
        let (mut prod, cons) = rtrb::RingBuffer::<f32>::new(48_000);
        tx.send(Command::AddPcm(Box::new(PcmSource::new(Channel::Voice, cons, 100, None, None))))
            .unwrap();
        // 50 frames queued: below the 100-frame prebuffer, so silence.
        for _ in 0..100 {
            prod.push(0.5).unwrap();
        }
        let mut out = vec![0.0; 64];
        m.render(&mut out);
        assert!(out.iter().all(|&v| v == 0.0));
        for _ in 0..1000 {
            prod.push(0.5).unwrap();
        }
        let mut out = vec![0.0; 1100];
        m.render(&mut out);
        // Fade-in reaches full level after SOURCE_FADE_FRAMES frames.
        assert!((out[1000] - 0.5).abs() < 1e-3, "{}", out[1000]);
        assert!(out[0] < 0.01);
    }

    #[test]
    fn music_resumes_only_after_four_fifths_of_its_ring_refills() {
        let ring_frames = 5 * ENGINE_SAMPLE_RATE as usize;
        let (mut prod, cons) = rtrb::RingBuffer::<f32>::new(ring_frames * ENGINE_CHANNELS);
        let initial = vec![0.1; ring_frames * ENGINE_CHANNELS];
        prod.push_entire_slice(&initial).unwrap();
        let starved = Arc::new(AtomicBool::new(false));
        let mut source = PcmSource::new_with_rebuffer(
            Channel::Music,
            cons,
            ENGINE_SAMPLE_RATE as usize,
            ring_frames * 4 / 5,
            None,
            None,
            Some(starved.clone()),
        );
        let mut bus = vec![0.0; 480 * ENGINE_CHANNELS];
        let mut tmp = Vec::new();

        // A two-second source pause fits inside the deep ring.
        for _ in 0..(2 * ENGINE_SAMPLE_RATE as usize / 480) {
            assert!(source.mix_into(&mut bus, &mut tmp));
        }
        assert_eq!(source.underruns, 0);

        // Drain what remains, then confirm the producer must refill to 80%
        // before this source starts consuming again.
        for _ in 0..(3 * ENGINE_SAMPLE_RATE as usize / 480) {
            source.mix_into(&mut bus, &mut tmp);
        }
        source.mix_into(&mut bus, &mut tmp);
        assert_eq!(source.underruns, 1);
        assert!(starved.load(Ordering::Relaxed));
        let below_threshold = vec![0.1; ring_frames * 7 / 10 * ENGINE_CHANNELS];
        prod.push_entire_slice(&below_threshold).unwrap();
        let queued = source.queued_samples();
        source.mix_into(&mut bus, &mut tmp);
        assert!(!source.playing);
        assert_eq!(source.queued_samples(), queued);

        let to_threshold = vec![0.1; ring_frames / 10 * ENGINE_CHANNELS];
        prod.push_entire_slice(&to_threshold).unwrap();
        source.mix_into(&mut bus, &mut tmp);
        assert!(source.playing);
        assert_eq!(source.underruns, 1);
    }

    #[test]
    fn jitter_buffer_caps_latency() {
        let (mut m, _params, tx) = mixer();
        let (mut prod, cons) = rtrb::RingBuffer::<f32>::new(48_000);
        tx.send(Command::AddPcm(Box::new(PcmSource::new(Channel::Voice, cons, 10, Some(100), None))))
            .unwrap();
        // 1000 frames queued, cap is 100: older audio must be dropped.
        for i in 0..2000 {
            prod.push(i as f32).unwrap();
        }
        let mut out = vec![0.0; 2];
        m.render(&mut out);
        assert!(prod.slots() > 48_000 - 40, "queue was not trimmed");
    }

    #[test]
    fn abandoned_and_killed_sources_are_removed() {
        let (mut m, _params, tx) = mixer();
        let (prod, cons) = rtrb::RingBuffer::<f32>::new(1024);
        tx.send(Command::AddPcm(Box::new(PcmSource::new(Channel::Media, cons, 10, None, None))))
            .unwrap();
        let kill = Arc::new(AtomicBool::new(false));
        let (_prod2, cons2) = rtrb::RingBuffer::<f32>::new(1024);
        tx.send(Command::AddPcm(Box::new(PcmSource::new(
            Channel::Music,
            cons2,
            10,
            None,
            Some(kill.clone()),
        ))))
        .unwrap();
        let mut out = vec![0.0; 64];
        m.render(&mut out);
        assert_eq!(m.source_count(), 2);
        drop(prod);
        kill.store(true, Ordering::Relaxed);
        m.render(&mut out);
        assert_eq!(m.source_count(), 0);
    }

    /// The world voice's rendering without the Doppler shift, kept to prove
    /// that an unshifted voice renders the same samples, bit for bit.
    struct PannedReference {
        data: Arc<[f32]>,
        pos: usize,
        looped: bool,
        gain: (f32, f32),
        target: (f32, f32),
        occlusion: f32,
        occlusion_target: f32,
        lowpass: [f32; 2],
        first_glide: bool,
    }

    impl PannedReference {
        fn mix_into(&mut self, bus: &mut [f32]) {
            let frames = bus.len() / 2;
            let len = self.data.len() & !1;
            let target = self.target;
            let (dl, dr) = ((target.0 - self.gain.0) / frames as f32, (target.1 - self.gain.1) / frames as f32);
            let (mut gl, mut gr) = self.gain;
            let from = self.occlusion;
            let diff = self.occlusion_target - from;
            let tau = if self.first_glide {
                OCCLUSION_FIRST_SECS
            } else {
                OCCLUSION_SMOOTHING_SECS
            };
            let to = if diff.abs() < 1.0e-4 {
                self.first_glide = false;
                self.occlusion_target
            } else {
                from + diff * (1.0 - (-(frames as f32) / (tau * ENGINE_SAMPLE_RATE as f32)).exp())
            };
            self.occlusion = to;
            let filtered = from > 0.0 || to > 0.0;
            let (c0, c1) = (occlusion_coef(from, ENGINE_SAMPLE_RATE), occlusion_coef(to, ENGINE_SAMPLE_RATE));
            let (o0, o1) = (occlusion_gain(from), occlusion_gain(to));
            let (dc, dg) = ((c1 - c0) / frames as f32, (o1 - o0) / frames as f32);
            let (mut c, mut og) = (c0, o0);
            let [mut y1, mut y2] = self.lowpass;
            for f in 0..frames {
                if self.pos + 1 >= len {
                    if !self.looped {
                        break;
                    }
                    self.pos = 0;
                }
                let mut m = (self.data[self.pos] + self.data[self.pos + 1]) * 0.5;
                if filtered {
                    c += dc;
                    og += dg;
                    y1 += c * (m - y1);
                    y2 += c * (y1 - y2);
                    if y1.abs() < DENORMAL {
                        y1 = 0.0;
                    }
                    if y2.abs() < DENORMAL {
                        y2 = 0.0;
                    }
                    m = y2 * og;
                } else {
                    y1 = m;
                    y2 = m;
                }
                gl += dl;
                gr += dr;
                bus[2 * f] += m * gl;
                bus[2 * f + 1] += m * gr;
                self.pos += 2;
            }
            self.lowpass = [y1, y2];
            self.gain = target;
        }
    }

    /// A second of stereo noise with a tone.
    fn noise(seed: u32, frames: usize) -> Arc<[f32]> {
        let mut n = seed;
        (0..frames * 2)
            .map(|i| {
                n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let white = (n >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
                white * 0.6 + 0.3 * ((i / 2) as f32 * 0.05).sin()
            })
            .collect()
    }

    #[test]
    fn panned_voices_render_bit_for_bit_as_before() {
        let data = noise(5, 30_000);
        let mut voice = WorldVoice::new(9, Channel::Sfx, data.clone(), true, (0.8, 0.3));
        let mut reference = PannedReference {
            data,
            pos: 0,
            looped: true,
            gain: (0.8, 0.3),
            target: (0.8, 0.3),
            occlusion: 0.0,
            occlusion_target: 0.0,
            lowpass: [0.0; 2],
            first_glide: false,
        };
        let steps: [(usize, Option<(f32, f32)>, Option<f32>); 8] = [
            (480, None, None),
            (333, Some((0.2, 0.9)), None),
            (1024, None, Some(0.7)),
            (7, Some((1.0, 1.0)), None),
            (480, None, Some(0.2)),
            (4096, Some((0.0, 0.5)), Some(0.0)),
            (480, None, None),
            (961, Some((0.6, 0.6)), Some(1.0)),
        ];
        for (k, (frames, gain, occlusion)) in steps.into_iter().enumerate() {
            if let Some(g) = gain {
                voice.set_gain(g);
                reference.target = g;
            }
            if let Some(a) = occlusion {
                voice.set_occlusion(a);
                reference.occlusion_target = a;
                if k == 2 {
                    reference.first_glide = true;
                }
            }
            let (mut a, mut b) = (vec![0.0f32; frames * 2], vec![0.0f32; frames * 2]);
            voice.mix_into(&mut a);
            reference.mix_into(&mut b);
            assert!(a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()), "buffer {k} differs");
        }
    }

    #[test]
    fn a_doppler_rate_reads_the_clip_faster_or_slower_within_an_octave() {
        // a ramp: frame i holds i on both sides, so the output shows where
        // the voice read
        let ramp: Arc<[f32]> = (0..4_000).flat_map(|i| [i as f32, i as f32]).collect::<Vec<_>>().into();
        let read = |rate: f32, frames: usize| {
            let mut v = WorldVoice::new(1, Channel::Sfx, ramp.clone(), true, (1.0, 1.0));
            v.set_rate(rate);
            let mut out = vec![0.0f32; frames * 2];
            v.mix_into(&mut out);
            (v, out)
        };
        // set before the voice played: taken at once
        let (v, out) = read(2.0, 100);
        assert!(
            out.as_chunks::<2>()
                .0
                .iter()
                .enumerate()
                .all(|(f, s)| s[0] == 2.0 * f as f32 && s[1] == s[0])
        );
        assert_eq!((v.pos, v.frac), (400, 0.0));
        let (_, out) = read(0.5, 100);
        assert!(
            out.as_chunks::<2>()
                .0
                .iter()
                .enumerate()
                .all(|(f, s)| (s[0] - 0.5 * f as f32).abs() < 1e-4)
        );
        // clamped to an octave, and a broken value plays unshifted
        assert_eq!(read(10.0, 1).0.rate, MAX_RATE);
        assert_eq!(read(0.01, 1).0.rate, MIN_RATE);
        assert_eq!(read(f32::NAN, 1).0.rate, 1.0);
        // a later change glides over the next buffer, then holds
        let (mut v, _) = read(1.0, 10);
        v.set_rate(1.5);
        assert_eq!(v.rate, 1.0, "a playing voice glides");
        let mut out = vec![0.0f32; 200];
        v.mix_into(&mut out);
        let steps: Vec<f32> = out.as_chunks::<2>().0.windows(2).map(|w| w[1][0] - w[0][0]).collect();
        assert!(steps[0] < 1.05 && steps[98] > 1.45 && steps.windows(2).all(|w| w[1] >= w[0] - 1e-3));
        assert_eq!(v.rate, 1.5);
        // a looping voice wraps round past the end at any rate
        let short: Arc<[f32]> = (0..5).flat_map(|i| [i as f32, i as f32]).collect::<Vec<_>>().into();
        let mut v = WorldVoice::new(1, Channel::Sfx, short, true, (1.0, 1.0));
        v.set_rate(2.0);
        let mut out = vec![0.0f32; 12];
        v.mix_into(&mut out);
        let left: Vec<f32> = out.as_chunks::<2>().0.iter().map(|s| s[0]).collect();
        assert_eq!(left, [0.0, 2.0, 4.0, 1.0, 3.0, 0.0]);
    }

    /// A play past the voice cap is reported by id, and a voice fading out
    /// holds no slot against a play drained after its stop: a loop
    /// restarting while the mixer is full (a region crossing) still plays.
    #[test]
    fn plays_past_the_cap_are_reported_and_stopping_voices_hold_no_slot() {
        let params = Arc::new(SharedParams::new());
        let (tx, rx) = unbounded();
        let (dropped_tx, dropped_rx) = crossbeam_channel::bounded(MAX_WORLD + 2);
        let mut m = Mixer::new(params, rx, dropped_tx);
        let data: Arc<[f32]> = vec![0.1f32; 4_800].into();
        let play = |id: u64| Command::PlayWorld(WorldVoice::new(id, Channel::Sfx, data.clone(), true, (0.0, 0.0)));
        // fill the mixer, then one play too many, drained in one batch
        for id in 0..MAX_WORLD as u64 {
            tx.send(play(id)).unwrap();
        }
        tx.send(play(999)).unwrap();
        settle(&mut m);
        assert_eq!(dropped_rx.try_recv().ok(), Some(999), "the play past the cap is reported");
        assert!(dropped_rx.try_recv().is_err());
        // stop one voice and restart a loop in the same batch: the fading
        // voice frees its slot for the new play
        tx.send(Command::StopWorld(0)).unwrap();
        tx.send(play(1000)).unwrap();
        settle(&mut m);
        assert!(dropped_rx.try_recv().is_err(), "the restart plays, nothing is reported");
        assert!(m.world.iter().any(|w| w.id == 1000), "the restarted voice is in the mix");
        assert!(!m.world.iter().any(|w| w.id == 0), "the stopped voice faded out");
    }
}
