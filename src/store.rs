//! Global state, persistence and every mutating operation.
//!
//! Design notes:
//!
//! * **One lock, short critical sections** — all state lives behind a single
//!   `Mutex`, but host calls (`World::spawn_particle`, ...) are never made while
//!   it is held, otherwise the host's re-entry check tears the plugin store down.
//! * **Persist on change** — edits come from human-typed commands, so writing
//!   the file straight away is cheap and crash-safe; `players.json` stays small.
//! * **Atomic writes** — write to a temp file, then rename.
//! * **Language-neutral errors** — every failure is a typed [`Error`]; the
//!   localization layer turns it into text for the requesting player.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::wit::pumpkin::plugin::particles::Particle;

use crate::config::Config;
use crate::model::{Clip, Playhead, Profile, Step, Store};
use crate::particles;

/// A single particle emission request (world coordinates are added by the caller).
pub struct Emit {
    pub particle: Particle,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub spread: f64,
    pub speed: f64,
    pub count: i32,
}

/// Effective quota for one player.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_clips: usize,
    pub max_steps: usize,
}

/// Business errors, deliberately free of any localized text.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// `on_load` has not finished yet.
    NotReady,
    /// No profile stored for this uuid.
    NoProfile,
    /// Clip name not found.
    ClipNotFound(String),
    /// Clip name already taken.
    ClipExists(String),
    /// Clip quota reached.
    ClipLimit { max: usize, cur: usize },
    /// Step quota reached.
    StepLimit { name: String, max: usize },
    /// Clip or step name is malformed.
    BadClipName,
    /// Particle name is unknown.
    UnknownParticle(String),
    /// `block` / `item` cannot be rendered without extra data.
    UnsupportedParticle,
    /// Particle count out of range.
    CountRange { max: i32 },
    /// Step duration out of range.
    DurationRange { max: u32 },
    /// Emission interval out of range.
    IntervalRange { max: u32 },
    /// Interval exceeds the step duration.
    IntervalTooLarge { duration: u32 },
    /// Speed out of range.
    SpeedRange,
    /// Spread out of range.
    SpreadRange,
    /// Offset out of range.
    OffsetRange { max: f64 },
    /// Orbit radius out of range.
    RadiusRange { max: f64 },
    /// Orbit period out of range.
    PeriodRange { min: u32, max: u32 },
    /// Unknown step field name.
    UnknownField(String),
    /// Step index out of range.
    IndexRange { max: usize },
    /// Clip has no steps yet.
    EmptyClip(String),
}

/// Short alias for results carrying a typed [`Error`].
pub type Res<T> = Result<T, Error>;

/// Fastest allowed orbit period (ticks per revolution).
pub const ORBIT_MIN_PERIOD: u32 = 4;
/// Slowest allowed orbit period (ticks per revolution).
pub const ORBIT_MAX_PERIOD: u32 = 1200;

/// Runtime state (`dir`, `data_path` and `heads` are not persisted).
pub struct State {
    pub cfg: Config,
    pub data: Store,
    pub dir: String,
    pub data_path: String,
    /// uuid → playhead.
    pub heads: HashMap<String, Playhead>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Lock the global state; `None` until [`init`] has run.
pub fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Load config and save file (`on_load` calls this once).
pub fn init(data_dir: &str) {
    let cfg = Config::load(data_dir);
    let data_path = format!("{data_dir}/players.json");
    let data = match std::fs::read_to_string(&data_path) {
        Ok(text) => match serde_json::from_str::<Store>(&text) {
            Ok(store) => store,
            Err(err) => {
                log(
                    LogLevel::Warn,
                    &format!("headfx: cannot parse players.json ({err}), all clips disabled"),
                );
                Store::default()
            }
        },
        Err(_) => Store::default(),
    };

    let clips: usize = data.players.values().map(|p| p.clips.len()).sum();
    log(
        LogLevel::Info,
        &format!(
            "headfx: loaded {} player(s) / {} clip(s); clip quota {} (op {})",
            data.players.len(),
            clips,
            cfg.max_clips,
            cfg.max_clips_op
        ),
    );

    *state() = Some(State {
        cfg,
        data,
        dir: data_dir.to_string(),
        data_path,
        heads: HashMap::new(),
    });
}

/// Serialize and write the save file.
pub fn save() {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return;
    };
    let text = match serde_json::to_string_pretty(&st.data) {
        Ok(text) => text,
        Err(err) => {
            log(LogLevel::Warn, &format!("headfx: cannot serialize save: {err}"));
            return;
        }
    };
    write_atomic(&st.data_path, &text);
}

/// Persist after a mutation when the config asks for it.
pub fn save_if_changed() {
    let auto = {
        let guard = state();
        guard.as_ref().is_some_and(|st| st.cfg.save_on_change)
    };
    if auto {
        save();
    }
}

fn write_atomic(path: &str, text: &str) {
    let tmp = format!("{path}.tmp");
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, path).is_ok() {
        return;
    }
    if let Err(err) = std::fs::write(path, text) {
        log(LogLevel::Warn, &format!("headfx: cannot write {path}: {err}"));
    }
}

/// Re-read `config.json`, keeping data and playheads.
pub fn reload_config() {
    let dir = {
        let guard = state();
        match guard.as_ref() {
            Some(st) => st.dir.clone(),
            None => return,
        }
    };
    let cfg = Config::load(&dir);
    let mut guard = state();
    if let Some(st) = guard.as_mut() {
        st.cfg = cfg;
    }
}

/// Effective quota of a player.
#[must_use]
pub fn limits(st: &State, profile: &Profile, is_op: bool) -> Limits {
    let cfg = &st.cfg;
    Limits {
        max_clips: profile
            .quota
            .unwrap_or(if is_op { cfg.max_clips_op } else { cfg.max_clips }),
        max_steps: if is_op { cfg.max_steps_op } else { cfg.max_steps },
    }
}

/// Create the profile if missing and refresh the stored name; returns `true` when created.
pub fn ensure_profile(uuid: &str, name: &str) -> bool {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return false;
    };
    match st.data.players.get_mut(uuid) {
        Some(p) => {
            if p.name != name {
                p.name = name.to_string();
            }
            false
        }
        None => {
            st.data.players.insert(uuid.to_string(), Profile {
                name: name.to_string(),
                ..Profile::default()
            });
            true
        }
    }
}

/// Normalize and validate a clip name: lowercase letters, digits, `_`, `-`, length 1..=16.
pub fn normalize_clip_name(raw: &str) -> Res<String> {
    let name = raw.trim().to_ascii_lowercase();
    if name.is_empty() || name.len() > 16 {
        return Err(Error::BadClipName);
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(Error::BadClipName);
    }
    Ok(name)
}

/// Validate (and lightly clamp) a step.
pub fn validate_step(st: &State, mut step: Step) -> Res<Step> {
    let cfg = &st.cfg;
    let Some(particle) = particles::lookup(&step.particle) else {
        return Err(Error::UnknownParticle(step.particle.clone()));
    };
    if !particles::is_renderable(particle) {
        return Err(Error::UnsupportedParticle);
    }
    step.particle = step
        .particle
        .to_ascii_lowercase()
        .replace('-', "_")
        .replace("minecraft:", "");
    if step.count < 1 || step.count > cfg.max_count_per_step {
        return Err(Error::CountRange {
            max: cfg.max_count_per_step,
        });
    }
    if step.duration < 1 || step.duration > cfg.max_duration_ticks {
        return Err(Error::DurationRange {
            max: cfg.max_duration_ticks,
        });
    }
    if step.interval < 1 || step.interval > cfg.max_interval_ticks {
        return Err(Error::IntervalRange {
            max: cfg.max_interval_ticks,
        });
    }
    if step.interval > step.duration {
        step.interval = step.duration;
    }
    if !step.speed.is_finite() || step.speed < 0.0 || step.speed > 2.0 {
        return Err(Error::SpeedRange);
    }
    if !step.spread.is_finite() || step.spread < 0.0 || step.spread > 2.0 {
        return Err(Error::SpreadRange);
    }
    for v in [step.dx, step.dy, step.dz] {
        if !v.is_finite() || v.abs() > cfg.max_offset {
            return Err(Error::OffsetRange {
                max: cfg.max_offset,
            });
        }
    }
    if !step.radius.is_finite() || step.radius < 0.0 || step.radius > cfg.max_offset {
        return Err(Error::RadiusRange {
            max: cfg.max_offset,
        });
    }
    if step.period < ORBIT_MIN_PERIOD || step.period > ORBIT_MAX_PERIOD {
        return Err(Error::PeriodRange {
            min: ORBIT_MIN_PERIOD,
            max: ORBIT_MAX_PERIOD,
        });
    }
    if !step.phase.is_finite() {
        step.phase = 0.0;
    }
    step.phase = step.phase.rem_euclid(360.0);
    Ok(step)
}

/// Create an empty clip.
pub fn create_clip(uuid: &str, raw_name: &str, is_op: bool) -> Res<String> {
    let name = normalize_clip_name(raw_name)?;
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return Err(Error::NotReady);
    };
    let max_clips = if is_op {
        st.cfg.max_clips_op
    } else {
        st.cfg.max_clips
    };
    let Some(profile) = st.data.players.get_mut(uuid) else {
        return Err(Error::NoProfile);
    };
    if profile.clip(&name).is_some() {
        return Err(Error::ClipExists(name));
    }
    let max = profile.quota.unwrap_or(max_clips);
    if profile.clips.len() >= max {
        return Err(Error::ClipLimit {
            max,
            cur: profile.clips.len(),
        });
    }
    profile.clips.push(Clip::new(name.clone()));
    Ok(name)
}

/// Delete a clip, stopping playback if it was active.
pub fn delete_clip(uuid: &str, name: &str) -> Res<()> {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return Err(Error::NotReady);
    };
    let Some(profile) = st.data.players.get_mut(uuid) else {
        return Err(Error::NoProfile);
    };
    let Some(index) = profile.index_of(name) else {
        return Err(Error::ClipNotFound(name.to_string()));
    };
    profile.clips.remove(index);
    if profile.active.as_deref() == Some(name) {
        profile.active = None;
        st.heads.remove(uuid);
    }
    Ok(())
}

/// Remove every step of a clip.
pub fn clear_clip(uuid: &str, name: &str) -> Res<()> {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return Err(Error::NotReady);
    };
    let Some(profile) = st.data.players.get_mut(uuid) else {
        return Err(Error::NoProfile);
    };
    let Some(clip) = profile.clip_mut(name) else {
        return Err(Error::ClipNotFound(name.to_string()));
    };
    clip.steps.clear();
    if profile.active.as_deref() == Some(name) {
        profile.active = None;
        st.heads.remove(uuid);
    }
    Ok(())
}

/// Append a step and return its index (1-based).
pub fn add_step(uuid: &str, name: &str, step: Step, is_op: bool) -> Res<usize> {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return Err(Error::NotReady);
    };
    let step = validate_step(st, step)?;
    let max_steps = {
        let Some(profile) = st.data.players.get(uuid) else {
            return Err(Error::NoProfile);
        };
        limits(st, profile, is_op).max_steps
    };
    let Some(profile) = st.data.players.get_mut(uuid) else {
        return Err(Error::NoProfile);
    };
    let Some(clip) = profile.clip_mut(name) else {
        return Err(Error::ClipNotFound(name.to_string()));
    };
    if clip.steps.len() >= max_steps {
        return Err(Error::StepLimit {
            name: name.to_string(),
            max: max_steps,
        });
    }
    clip.steps.push(step);
    let new_index = clip.steps.len();
    // Rewriting the active clip restarts its timeline.
    if profile.active.as_deref() == Some(name) {
        st.heads.remove(uuid);
    }
    Ok(new_index)
}

/// Remove one step (1-based index) and return it.
pub fn remove_step(uuid: &str, name: &str, index: usize) -> Res<Step> {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return Err(Error::NotReady);
    };
    let Some(profile) = st.data.players.get_mut(uuid) else {
        return Err(Error::NoProfile);
    };
    let Some(clip) = profile.clip_mut(name) else {
        return Err(Error::ClipNotFound(name.to_string()));
    };
    if clip.steps.is_empty() {
        return Err(Error::EmptyClip(name.to_string()));
    }
    if index == 0 || index > clip.steps.len() {
        return Err(Error::IndexRange {
            max: clip.steps.len(),
        });
    }
    let removed = clip.steps.remove(index - 1);
    let reset = profile.active.as_deref() == Some(name);
    if reset {
        st.heads.remove(uuid);
    }
    Ok(removed)
}

/// Change one numeric field of a step.
pub fn set_field(uuid: &str, name: &str, index: usize, field: &str, value: f64) -> Res<()> {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return Err(Error::NotReady);
    };
    let cfg_max_count = st.cfg.max_count_per_step;
    let cfg_max_duration = st.cfg.max_duration_ticks;
    let cfg_max_interval = st.cfg.max_interval_ticks;
    let cfg_max_offset = st.cfg.max_offset;

    let Some(profile) = st.data.players.get_mut(uuid) else {
        return Err(Error::NoProfile);
    };
    let Some(clip) = profile.clip_mut(name) else {
        return Err(Error::ClipNotFound(name.to_string()));
    };
    if clip.steps.is_empty() {
        return Err(Error::EmptyClip(name.to_string()));
    }
    if index == 0 || index > clip.steps.len() {
        return Err(Error::IndexRange {
            max: clip.steps.len(),
        });
    }
    let step = &mut clip.steps[index - 1];

    match field.to_ascii_lowercase().as_str() {
        "count" => {
            let v = round_to_i32(value);
            if !(1..=cfg_max_count).contains(&v) {
                return Err(Error::CountRange { max: cfg_max_count });
            }
            step.count = v;
        }
        "duration" => {
            let v = round_to_u32(value);
            if v < 1 || v > cfg_max_duration {
                return Err(Error::DurationRange {
                    max: cfg_max_duration,
                });
            }
            step.duration = v;
            if step.interval > step.duration {
                step.interval = step.duration;
            }
        }
        "interval" => {
            let v = round_to_u32(value);
            if v < 1 || v > cfg_max_interval {
                return Err(Error::IntervalRange {
                    max: cfg_max_interval,
                });
            }
            if v > step.duration {
                return Err(Error::IntervalTooLarge {
                    duration: step.duration,
                });
            }
            step.interval = v;
        }
        "speed" => {
            if !(0.0..=2.0).contains(&value) {
                return Err(Error::SpeedRange);
            }
            step.speed = value;
        }
        "spread" => {
            if !(0.0..=2.0).contains(&value) {
                return Err(Error::SpreadRange);
            }
            step.spread = value;
        }
        "dx" | "dy" | "dz" => {
            if value.abs() > cfg_max_offset {
                return Err(Error::OffsetRange { max: cfg_max_offset });
            }
            match field.to_ascii_lowercase().as_str() {
                "dx" => step.dx = value,
                "dy" => step.dy = value,
                _ => step.dz = value,
            }
        }
        "radius" => {
            if !value.is_finite() || !(0.0..=cfg_max_offset).contains(&value) {
                return Err(Error::RadiusRange { max: cfg_max_offset });
            }
            step.radius = value;
        }
        "period" => {
            let v = round_to_u32(value);
            if v < ORBIT_MIN_PERIOD || v > ORBIT_MAX_PERIOD {
                return Err(Error::PeriodRange {
                    min: ORBIT_MIN_PERIOD,
                    max: ORBIT_MAX_PERIOD,
                });
            }
            step.period = v;
        }
        "phase" => {
            if !value.is_finite() {
                return Err(Error::RadiusRange { max: cfg_max_offset });
            }
            step.phase = value.rem_euclid(360.0);
        }
        other => return Err(Error::UnknownField(other.to_string())),
    }
    Ok(())
}

fn round_to_i32(v: f64) -> i32 {
    if v.is_nan() {
        0
    } else if v > f64::from(i32::MAX) {
        i32::MAX
    } else if v < f64::from(i32::MIN) {
        i32::MIN
    } else {
        v.round() as i32
    }
}

fn round_to_u32(v: f64) -> u32 {
    if v.is_nan() || v <= 0.0 {
        0
    } else if v > f64::from(u32::MAX) {
        u32::MAX
    } else {
        v.round() as u32
    }
}

/// Start looping a clip; `loops` = `None` means forever.
pub fn start(uuid: &str, name: &str, loops: Option<u32>) -> Res<usize> {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return Err(Error::NotReady);
    };
    let Some(profile) = st.data.players.get_mut(uuid) else {
        return Err(Error::NoProfile);
    };
    let Some(clip) = profile.clip(name) else {
        return Err(Error::ClipNotFound(name.to_string()));
    };
    if clip.steps.is_empty() {
        return Err(Error::EmptyClip(name.to_string()));
    }
    let steps = clip.steps.len();
    profile.active = Some(name.to_string());
    st.heads.insert(uuid.to_string(), Playhead {
        step: 0,
        tick: 0,
        clip_tick: 0,
        loops_left: loops,
    });
    Ok(steps)
}

/// Stop playback; returns whether anything was playing.
pub fn stop(uuid: &str) -> bool {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return false;
    };
    let Some(profile) = st.data.players.get_mut(uuid) else {
        return false;
    };
    let was = profile.active.take().is_some();
    st.heads.remove(uuid);
    was
}

/// Advance one player by one tick and return the emissions for this tick.
///
/// `budget` is the server-wide particle budget and is decremented in place.
pub fn plan_tick(uuid: &str, budget: &mut i32) -> Option<Vec<Emit>> {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return None;
    };

    let (emits, finished) = {
        let Some(profile) = st.data.players.get(uuid) else {
            return None;
        };
        let active = profile.active.as_deref()?;
        let Some(clip) = profile.clip(active) else {
            return None;
        };
        if clip.steps.is_empty() {
            return None;
        }

        let mut head = st.heads.get(uuid).copied().unwrap_or_default();
        if head.step >= clip.steps.len() {
            head.step = 0;
            head.tick = 0;
        }
        let step = &clip.steps[head.step];
        let interval = step.interval.max(1);

        let mut emits = Vec::new();
        if head.tick % interval == 0 && *budget > 0 {
            if let Some(particle) = particles::lookup(&step.particle) {
                let count = step.count.clamp(1, 64);
                let (dx, dz) = step.offset_at(head.clip_tick);
                *budget -= count;
                emits.push(Emit {
                    particle,
                    dx,
                    dy: step.dy,
                    dz,
                    spread: step.spread,
                    speed: step.speed,
                    count,
                });
            }
        }

        head.tick += 1;
        head.clip_tick += 1;
        let mut finished = false;
        if head.tick >= step.duration.max(1) {
            head.tick = 0;
            head.step += 1;
            if head.step >= clip.steps.len() {
                head.step = 0;
                if let Some(left) = head.loops_left.as_mut() {
                    *left = left.saturating_sub(1);
                    if *left == 0 {
                        finished = true;
                    }
                }
            }
        }

        if finished {
            st.heads.remove(uuid);
            (emits, true)
        } else {
            st.heads.insert(uuid.to_string(), head);
            (emits, false)
        }
    };

    if finished {
        if let Some(profile) = st.data.players.get_mut(uuid) {
            profile.active = None;
        }
    }

    if emits.is_empty() { None } else { Some(emits) }
}

/// Drop the in-memory playhead of a player (called on disconnect).
pub fn forget_runtime(uuid: &str) {
    let mut guard = state();
    if let Some(st) = guard.as_mut() {
        st.heads.remove(uuid);
    }
}

/// Set or clear a per-player clip quota.
pub fn set_quota(uuid: &str, quota: Option<usize>) -> Res<()> {
    let mut guard = state();
    let Some(st) = guard.as_mut() else {
        return Err(Error::NotReady);
    };
    let Some(profile) = st.data.players.get_mut(uuid) else {
        return Err(Error::NoProfile);
    };
    profile.quota = quota;
    Ok(())
}

/// Overview numbers: profiles, clips, players currently playing.
#[must_use]
pub fn stats() -> (usize, usize, usize) {
    let guard = state();
    let Some(st) = guard.as_ref() else {
        return (0, 0, 0);
    };
    let clips: usize = st.data.players.values().map(|p| p.clips.len()).sum();
    let active = st
        .data
        .players
        .values()
        .filter(|p| p.active.is_some())
        .count();
    (st.data.players.len(), clips, active)
}
