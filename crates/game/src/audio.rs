//! The orrery's music (src/audio/audio.ts): each sphere chimes as it completes an orbit, fast
//! spheres hum as drones, and a full alignment rings an octave below the slowest. What to play is
//! decided by [`schedule`] (pure, tested natively); [`Music`] plays it with Web Audio.

use std::collections::HashMap;

const MAX_VOICES: u32 = 12;
const DRONE_RATE: f64 = 8.0;
/// A3: low enough to be warm, high enough for laptop and phone speakers.
const BASE_HZ: f64 = 220.0;
const TOP_HZ: f64 = BASE_HZ * 8.0;

/// Pitch for a period: the slowest sphere is A3; ratios of periods are just intervals, folded into three octaves.
pub fn pitch_for(p: f64, slowest: f64) -> f64 {
    let mut f = BASE_HZ * (slowest / p);
    while f >= TOP_HZ {
        f /= 2.0;
    }
    f
}

/// The Grand Conjunction rings an octave below the slowest sphere.
pub fn gc_pitch(slowest: f64) -> f64 {
    pitch_for(slowest, slowest) / 2.0
}

/// Overtones of a chime as (multiple of the note, loudness, decay as a share of the note's).
/// Whole-number multiples (a plucked, music-box-like brass tone) so the overtones of a chord of just
/// intervals coincide rather than beat; the upper ones fade first, leaving a pure tone.
pub const BELL_PARTIALS: [(f64, f64, f64); 4] = [
    (1.0, 1.0, 1.0),
    (2.0, 0.32, 0.55),
    (3.0, 0.12, 0.32),
    (4.0, 0.05, 0.2),
];

/// A sphere in a live tuning: `key` is "hall:sphere", `p` its period in beats.
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub key: String,
    pub p: f64,
}

/// A Hall's tuning: its full cycle in beats (infinite if none) and how many spheres it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cycle {
    pub full_l: f64,
    pub n: usize,
}

/// One chime: pitch, seconds after now, loudness, decay seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub f: f64,
    pub at: f64,
    pub gain: f64,
    pub decay: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Spheres too fast to chime: (key, pitch, loudness).
    pub drones: Vec<(String, f64, f64)>,
    pub bells: Vec<Strike>,
}

/// Seconds between the notes of a Listen arpeggio.
pub const AUDITION_GAP: f64 = 0.18;
/// Seconds from a Listen arpeggio's last note to the chord.
pub const AUDITION_CHORD_AFTER: f64 = 0.35;

/// What to play when trying a draft. `Some(k)`: period `k` just changed, so it sounds loud with the
/// rest of the draft soft beneath it. `None` (Listen): the draft slowest to fastest, then together.
/// `tuned_to` is the slowest period still playing elsewhere (other Halls), so the draft is pitched as
/// the music will be once it is engaged.
pub fn audition_strikes(periods: &[f64], changed: Option<usize>, tuned_to: f64) -> Vec<Strike> {
    let Some(slowest) = periods.iter().copied().reduce(f64::max) else {
        return Vec::new();
    };
    let slowest = slowest.max(tuned_to);
    let strike = |p: f64, at: f64, gain: f64| Strike {
        f: pitch_for(p, slowest),
        at,
        gain,
        decay: 1.6,
    };
    match changed {
        Some(k) => {
            let Some(&lead) = periods.get(k) else {
                return Vec::new();
            };
            let mut out = vec![strike(lead, 0.0, 0.3)];
            out.extend(
                (periods.iter().enumerate())
                    .filter(|&(i, _)| i != k)
                    .map(|(_, &p)| strike(p, 0.0, 0.1)),
            );
            out
        }
        None => {
            let mut order = periods.to_vec();
            order.sort_by(|a, b| b.total_cmp(a));
            let mut out: Vec<Strike> = (order.iter().enumerate())
                .map(|(i, &p)| strike(p, i as f64 * AUDITION_GAP, 0.22))
                .collect();
            let chord = out.last().map_or(0.0, |s| s.at) + AUDITION_CHORD_AFTER;
            out.extend(periods.iter().map(|&p| strike(p, chord, 0.15)));
            out
        }
    }
}

/// What to play for a frame in which beats `b0` → `b1` passed in `dt` seconds at `tempo` beats/s.
pub fn schedule(all: &[Voice], cycles: &[Cycle], b0: f64, b1: f64, dt: f64, tempo: f64) -> Plan {
    let mut plan = Plan::default();
    if all.is_empty() {
        return plan;
    }
    let slowest = all.iter().map(|x| x.p).fold(f64::NEG_INFINITY, f64::max);
    let drone = |x: &Voice| tempo / x.p > DRONE_RATE;
    let n_drones = all.iter().filter(|x| drone(x)).count();
    for x in all.iter().filter(|x| drone(x)) {
        plan.drones.push((
            x.key.clone(),
            pitch_for(x.p, slowest),
            0.05 / (n_drones as f64).sqrt(),
        ));
    }
    let beats = b1 - b0;
    if beats <= 0.0 || beats > 48.0 {
        return plan;
    }
    let mut b = b0 + 1.0;
    while b <= b1 {
        let at = 0.04 + ((b - b0 - 1.0) / beats) * dt.min(0.1);
        let ring: Vec<&Voice> = all.iter().filter(|x| !drone(x) && b % x.p == 0.0).collect();
        // Chimes that sound together share the loudness of one, so a full chord is a chord, not a crash.
        let each = 0.2 / (ring.len().max(1) as f64).sqrt();
        for x in &ring {
            plan.bells.push(Strike {
                f: pitch_for(x.p, slowest),
                at,
                gain: each,
                decay: 1.6,
            });
        }
        for c in cycles {
            if c.full_l.is_finite() && b % c.full_l == 0.0 && c.n > 1 && ring.len() > 1 {
                plan.bells.push(Strike {
                    f: gc_pitch(slowest),
                    at,
                    gain: 0.2,
                    decay: 3.0,
                });
            }
        }
        b += 1.0;
    }
    plan
}

/// A short, dark room for the bells to ring in (generated, so nothing is downloaded).
fn room_impulse(rate: f32, seconds: f64, decay: f64) -> Vec<f32> {
    let n = (rate as f64 * seconds).floor() as usize;
    let mut seed: u32 = 1;
    let mut out = vec![0.0; n * 2];
    for ch in 0..2 {
        let mut lp = 0.0f64;
        for i in 0..n {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = seed as f64 / 2f64.powi(31) - 1.0;
            let t = i as f64 / rate as f64;
            let k = 0.35 + 0.5 * (t / seconds).min(1.0); // darker as it fades
            lp += (1.0 - k) * (noise - lp);
            out[ch * n + i] = (lp * (-t / decay).exp()) as f32;
        }
    }
    out
}

struct Graph {
    ctx: web_sys::AudioContext,
    master: web_sys::GainNode,
    bus: web_sys::GainNode,
}

/// Web Audio playback. Silent until [`Music::enable`] runs from a user gesture.
pub struct Music {
    g: Option<Graph>,
    voices: std::rc::Rc<std::cell::Cell<u32>>,
    drones: HashMap<String, (web_sys::OscillatorNode, web_sys::GainNode)>,
    /// The latest audition: its own bus and its notes. The next audition fades that bus out.
    auditioning: Option<(web_sys::GainNode, Vec<web_sys::OscillatorNode>)>,
    volume: f64,
    muted: bool,
    /// Wall-clock ms of the last attempt to restart a paused context.
    last_revive: f64,
}

impl Default for Music {
    fn default() -> Self {
        Music {
            g: None,
            voices: Default::default(),
            drones: HashMap::new(),
            auditioning: None,
            volume: 0.6,
            muted: true,
            last_revive: f64::NEG_INFINITY,
        }
    }
}

impl Music {
    pub fn ready(&self) -> bool {
        self.g.is_some()
    }

    fn build() -> Result<Graph, wasm_bindgen::JsValue> {
        let ctx = web_sys::AudioContext::new()?;
        let comp = ctx.create_dynamics_compressor()?;
        comp.threshold().set_value(-14.0);
        comp.knee().set_value(10.0);
        comp.ratio().set_value(3.0);
        comp.attack().set_value(0.005);
        comp.release().set_value(0.25);
        let tone = ctx.create_biquad_filter()?;
        tone.set_type(web_sys::BiquadFilterType::Lowpass);
        tone.frequency().set_value(5200.0);
        tone.q().set_value(0.5);
        let room = ctx.create_convolver()?;
        let rate = ctx.sample_rate();
        let ir = room_impulse(rate, 2.2, 0.55);
        let n = ir.len() / 2;
        let buf = ctx.create_buffer(2, n as u32, rate)?;
        buf.copy_to_channel(&ir[..n], 0)?;
        buf.copy_to_channel(&ir[n..], 1)?;
        room.set_buffer(Some(&buf));
        let wet = ctx.create_gain()?;
        wet.gain().set_value(0.3);
        let bus = ctx.create_gain()?;
        let master = ctx.create_gain()?;
        bus.connect_with_audio_node(&tone)?;
        tone.connect_with_audio_node(&comp)?;
        tone.connect_with_audio_node(&room)?
            .connect_with_audio_node(&wet)?
            .connect_with_audio_node(&comp)?;
        comp.connect_with_audio_node(&master)?
            .connect_with_audio_node(&ctx.destination())?;
        Ok(Graph { ctx, master, bus })
    }

    fn state(&self) -> Option<web_sys::AudioContextState> {
        self.g.as_ref().map(|g| g.ctx.state())
    }

    /// Must be called from a user gesture.
    pub fn enable(&mut self) {
        if self.state() == Some(web_sys::AudioContextState::Closed) {
            // A closed context never plays again: start over with a new one.
            self.g = None;
            self.drones.clear();
            self.auditioning = None;
            self.voices = Default::default();
        }
        if self.g.is_none() {
            self.g = Self::build().ok();
        }
        if let Some(g) = &self.g {
            let _ = g.ctx.resume();
        }
        self.apply();
    }

    /// Starts the sound again if the browser paused it. Safari does that on its own (sleep, a
    /// background tab, a new output device), and a paused context stays silent until resumed.
    /// Does nothing when muted, never started, or already playing. Best called from a gesture.
    pub fn revive(&mut self) {
        let Some(state) = self.state() else { return };
        if self.muted || state == web_sys::AudioContextState::Running {
            return;
        }
        self.last_revive = js_sys::Date::now();
        self.enable();
    }

    pub fn set(&mut self, volume: f64, muted: bool) {
        self.volume = volume;
        self.muted = muted;
        self.apply();
    }

    fn apply(&self) {
        if let Some(g) = &self.g {
            let v = if self.muted { 0.0 } else { self.volume * 0.5 };
            let _ = g
                .master
                .gain()
                .set_target_at_time(v as f32, g.ctx.current_time(), 0.05);
        }
    }

    /// Starts one bell note into `out` and returns its oscillators (fundamental first).
    fn ring(
        g: &Graph,
        out: &web_sys::AudioNode,
        s: Strike,
        now: f64,
    ) -> Vec<web_sys::OscillatorNode> {
        let when = now + s.at;
        let mut nodes = Vec::new();
        for (m, a, share) in BELL_PARTIALS {
            if s.f * m > 9000.0 {
                break;
            }
            let (Ok(o), Ok(gain)) = (g.ctx.create_oscillator(), g.ctx.create_gain()) else {
                break;
            };
            let d = s.decay * share;
            o.frequency().set_value((s.f * m) as f32);
            // A soft strike (8 ms) instead of a click, then each overtone fades on its own clock.
            let p = gain.gain();
            let _ = p.set_value_at_time(0.0, when);
            let _ = p.linear_ramp_to_value_at_time((s.gain * a) as f32, when + 0.008);
            let _ = p.exponential_ramp_to_value_at_time(0.0001, when + d);
            let _ = o
                .connect_with_audio_node(&gain)
                .and_then(|n| n.connect_with_audio_node(out));
            let _ = o.start_with_when(when);
            let _ = o.stop_with_when(when + d + 0.05);
            nodes.push(o);
        }
        nodes
    }

    fn bell(&self, s: Strike, now: f64) {
        let Some(g) = &self.g else { return };
        if self.voices.get() >= MAX_VOICES {
            return;
        }
        let nodes = Self::ring(g, &g.bus, s, now);
        let Some(fundamental) = nodes.first() else {
            return;
        };
        self.voices.set(self.voices.get() + 1);
        let voices = self.voices.clone();
        let done = wasm_bindgen::closure::Closure::once_into_js(move || {
            voices.set(voices.get().saturating_sub(1))
        });
        fundamental.set_onended(Some(wasm_bindgen::JsCast::unchecked_ref(&done)));
    }

    /// Plays a draft being tried (see [`audition_strikes`]) beside the music, not in place of it:
    /// auditions never count against the music's voices. Each audition plays through a bus of its
    /// own, and the next one fades that bus out (leaving each note's envelope alone, so nothing
    /// jumps back up), so stepping quickly always sounds the latest choice. Silent when muted or
    /// never started.
    pub fn audition(&mut self, strikes: &[Strike]) {
        self.revive();
        if self.muted {
            return;
        }
        let Some(g) = &self.g else { return };
        let now = g.ctx.current_time();
        if let Some((bus, notes)) = self.auditioning.take() {
            let _ = bus.gain().set_target_at_time(0.0, now, 0.015);
            for o in notes {
                let _ = o.stop_with_when(now + 0.1);
            }
        }
        let Ok(bus) = g.ctx.create_gain() else { return };
        if bus.connect_with_audio_node(&g.bus).is_err() {
            return;
        }
        let notes = (strikes.iter())
            .flat_map(|&s| Self::ring(g, &bus, s, now))
            .collect();
        self.auditioning = Some((bus, notes));
    }

    /// Called every frame with the beats that just passed.
    pub fn frame(
        &mut self,
        all: &[Voice],
        cycles: &[Cycle],
        b0: f64,
        b1: f64,
        dt: f64,
        tempo: f64,
    ) {
        if self.muted || self.g.is_none() {
            return;
        }
        if self.state() != Some(web_sys::AudioContextState::Running) {
            // Frames run only while the page is visible: ask again, about once a second.
            if js_sys::Date::now() - self.last_revive > 1000.0 {
                self.revive();
            }
            return;
        }
        let Some(g) = &self.g else { return };
        if all.is_empty() {
            return;
        }
        let now = g.ctx.current_time();
        let plan = schedule(all, cycles, b0, b1, dt, tempo);
        let bus = g.bus.clone();
        let ctx = g.ctx.clone();
        for (key, f, gain) in &plan.drones {
            if !self.drones.contains_key(key) {
                let (Ok(osc), Ok(gn)) = (ctx.create_oscillator(), ctx.create_gain()) else {
                    continue;
                };
                osc.set_type(web_sys::OscillatorType::Sine);
                gn.gain().set_value(0.0);
                let _ = osc
                    .connect_with_audio_node(&gn)
                    .and_then(|n| n.connect_with_audio_node(&bus));
                let _ = osc.start();
                self.drones.insert(key.clone(), (osc, gn));
            }
            let (osc, gn) = &self.drones[key];
            let _ = osc.frequency().set_target_at_time(*f as f32, now, 0.1);
            let _ = gn.gain().set_target_at_time(*gain as f32, now, 0.4);
        }
        let gone: Vec<String> = self
            .drones
            .keys()
            .filter(|k| !plan.drones.iter().any(|(d, _, _)| d == *k))
            .cloned()
            .collect();
        for k in gone {
            if let Some((osc, gn)) = self.drones.remove(&k) {
                let _ = gn.gain().set_target_at_time(0.0, now, 0.3);
                let _ = osc.stop_with_when(now + 1.5);
            }
        }
        for s in plan.bells {
            self.bell(s, now);
        }
    }
}
