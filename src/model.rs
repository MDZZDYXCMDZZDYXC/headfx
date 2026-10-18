//! 数据模型：片段（Clip）、步骤（Step）、玩家档案（Profile）。
//!
//! 一个「片段」是一条**循环播放的时间线**：若干步骤首尾相接，每一步占据
//! `duration` 个 tick，并在其中每 `interval` 个 tick 发射一次粒子。
//! 片段之间按名称区分，玩家的当前片段名会写进存档，因此重启后继续播放。

use serde::{Deserialize, Serialize};

/// 时间线上的一个步骤。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    /// 粒子规范名（`flame`、`drip_water` 等）。
    pub particle: String,
    /// 相对头顶锚点的偏移（格）。
    #[serde(default)]
    pub dx: f64,
    #[serde(default)]
    pub dy: f64,
    #[serde(default)]
    pub dz: f64,
    /// 每次发射的粒子数量。
    #[serde(default = "default_count")]
    pub count: i32,
    /// 本步骤占用的 tick 数。
    #[serde(default = "default_duration")]
    pub duration: u32,
    /// 本步骤内的发射间隔（tick）。
    #[serde(default = "default_interval")]
    pub interval: u32,
    /// 粒子初速度。
    #[serde(default)]
    pub speed: f64,
    /// 粒子随机扩散半径。
    #[serde(default = "default_spread")]
    pub spread: f64,
    /// 环绕半径（格）；`0` 表示不环绕，直接用 `dx/dz`。
    #[serde(default)]
    pub radius: f64,
    /// 环绕一圈所需的 tick 数（20 tick = 1 秒）。
    #[serde(default = "default_period")]
    pub period: u32,
    /// 环绕起始相位（度）。
    #[serde(default)]
    pub phase: f64,
}

fn default_count() -> i32 {
    3
}

fn default_duration() -> u32 {
    40
}

fn default_interval() -> u32 {
    2
}

fn default_spread() -> f64 {
    0.25
}

fn default_period() -> u32 {
    40
}

impl Step {
    /// Build a step with the minimum arguments; the rest use defaults.
    #[must_use]
    pub fn new(particle: String, duration: u32) -> Self {
        Self {
            particle,
            dx: 0.0,
            dy: 0.0,
            dz: 0.0,
            count: default_count(),
            duration,
            interval: default_interval(),
            speed: 0.0,
            spread: default_spread(),
            radius: 0.0,
            period: default_period(),
            phase: 0.0,
        }
    }

    /// Whether this step orbits around the head anchor.
    #[must_use]
    pub fn orbits(&self) -> bool {
        self.radius > 0.0 && self.period > 0
    }

    /// Orbit offset for a given tick inside the clip.
    ///
    /// `clip_tick` keeps counting across loop boundaries so the motion stays
    /// continuous instead of snapping back to the start angle each cycle.
    #[must_use]
    pub fn offset_at(&self, clip_tick: u64) -> (f64, f64) {
        if !self.orbits() {
            return (self.dx, self.dz);
        }
        let phase = self.phase.to_radians();
        let theta =
            std::f64::consts::TAU * (clip_tick as f64) / f64::from(self.period.max(1)) + phase;
        (
            self.dx + self.radius * theta.cos(),
            self.dz + self.radius * theta.sin(),
        )
    }
}

/// 一个循环播放的片段。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clip {
    /// 片段名（小写，玩家内唯一）。
    pub name: String,
    #[serde(default)]
    pub steps: Vec<Step>,
}

impl Clip {
    #[must_use]
    pub fn new(name: String) -> Self {
        Self {
            name,
            steps: Vec::new(),
        }
    }

    /// 一轮循环的总 tick 数。
    #[must_use]
    pub fn total_ticks(&self) -> u64 {
        self.steps.iter().map(|s| u64::from(s.duration.max(1))).sum()
    }
}

/// 一位玩家的持久化档案。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Profile {
    /// 最后见到的玩家名（仅用于可读性与离线管理员操作）。
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub clips: Vec<Clip>,
    /// 正在循环的片段名；`None` 表示未播放。
    #[serde(default)]
    pub active: Option<String>,
    /// 管理员为单人下发的片段数量上限（`None` 表示沿用配置）。
    #[serde(default)]
    pub quota: Option<usize>,
}

impl Profile {
    /// 按名称查找片段。
    #[must_use]
    pub fn clip(&self, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.name == name)
    }

    /// 按名称查找片段（可变）。
    pub fn clip_mut(&mut self, name: &str) -> Option<&mut Clip> {
        self.clips.iter_mut().find(|c| c.name == name)
    }

    /// 片段在列表中的下标。
    #[must_use]
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }
}

/// 全服存档。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Store {
    /// 存档格式版本，便于后续迁移。
    #[serde(default = "default_version")]
    pub version: u32,
    /// uuid → 档案。
    #[serde(default)]
    pub players: std::collections::BTreeMap<String, Profile>,
}

fn default_version() -> u32 {
    1
}

impl Default for Store {
    fn default() -> Self {
        Self {
            version: default_version(),
            players: std::collections::BTreeMap::new(),
        }
    }
}

impl Store {
    /// 按玩家名（大小写不敏感）反查 uuid，用于管理员操作离线玩家。
    #[must_use]
    pub fn uuid_by_name(&self, name: &str) -> Option<String> {
        let needle = name.to_ascii_lowercase();
        self.players
            .iter()
            .find(|(_, p)| p.name.to_ascii_lowercase() == needle)
            .map(|(uuid, _)| uuid.clone())
    }
}

/// 播放头：一位玩家当前在片段时间线上的位置。
///
/// 只存在于内存，重启后从头开始（片段名 `active` 会持久化，所以效果会自动恢复）。
#[derive(Debug, Clone, Copy, Default)]
pub struct Playhead {
    /// 当前步骤下标。
    pub step: usize,
    /// 当前步骤内已过的 tick。
    pub tick: u32,
    /// 片段内累计 tick（跨循环递增，供环绕角度使用）。
    pub clip_tick: u64,
    /// `None` 表示无限循环；`Some(n)` 表示还剩 n 轮，用于 `/hfx once`。
    pub loops_left: Option<u32>,
}
