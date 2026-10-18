//! 插件配置：`<数据目录>/config.json`。
//!
//! 配置决定了两件事：**每位玩家能创建多少片段/步骤**（配额），以及
//! **单次发射的粒子量上限**（性能保护）。首次加载时自动生成默认值。

use pumpkin_plugin_api::logging::{LogLevel, log};
use serde::{Deserialize, Serialize};

/// 插件运行参数。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// 普通玩家的片段数量上限。
    pub max_clips: usize,
    /// 管理员（权限等级 ≥ 2）的片段数量上限。
    pub max_clips_op: usize,
    /// 普通玩家单个片段的步骤数量上限。
    pub max_steps: usize,
    /// 管理员单个片段的步骤数量上限。
    pub max_steps_op: usize,
    /// 单个步骤每 tick 发射的粒子数上限。
    pub max_count_per_step: i32,
    /// 单个步骤允许的最长持续 tick（20 tick = 1 秒）。
    pub max_duration_ticks: u32,
    /// 发射间隔上限（tick）。
    pub max_interval_ticks: u32,
    /// 全服每 tick 最多发出的粒子总数（性能兜底）。
    pub max_particles_per_tick: i32,
    /// 步骤偏移量的绝对值上限（格）。
    pub max_offset: f64,
    /// 玩家脚底到视线高度（格），Java 版为 1.62。
    pub eye_height: f64,
    /// 在视线高度之上再抬升的距离（格），用于让特效浮在头顶上方。
    pub head_gap: f64,
    /// 每次数据变更后立即落盘。
    pub save_on_change: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_clips: 3,
            max_clips_op: 8,
            max_steps: 8,
            max_steps_op: 16,
            max_count_per_step: 16,
            max_duration_ticks: 200,
            max_interval_ticks: 20,
            max_particles_per_tick: 256,
            max_offset: 4.0,
            eye_height: 1.62,
            head_gap: 0.45,
            save_on_change: true,
        }
    }
}

impl Config {
    /// 从数据目录载入配置；文件缺失时写出一份默认配置。
    #[must_use]
    pub fn load(data_dir: &str) -> Self {
        let path = format!("{data_dir}/config.json");
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Self>(&text) {
                Ok(cfg) => cfg.sanitized(),
                Err(err) => {
                    log(
                        LogLevel::Warn,
                        &format!("headfx: config.json 解析失败（{err}），改用默认配置"),
                    );
                    Self::default()
                }
            },
            Err(_) => {
                let cfg = Self::default();
                cfg.write(&path);
                cfg
            }
        }
    }

    /// 把明显不合理的配置夹到安全范围，避免一份坏配置打崩 TPS。
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.max_clips = self.max_clips.clamp(0, 64);
        self.max_clips_op = self.max_clips_op.clamp(self.max_clips, 128);
        self.max_steps = self.max_steps.clamp(1, 64);
        self.max_steps_op = self.max_steps_op.clamp(self.max_steps, 128);
        self.max_count_per_step = self.max_count_per_step.clamp(1, 256);
        self.max_duration_ticks = self.max_duration_ticks.clamp(1, 72000);
        self.max_interval_ticks = self.max_interval_ticks.clamp(1, 1200);
        self.max_particles_per_tick = self.max_particles_per_tick.clamp(16, 8192);
        self.max_offset = self.max_offset.clamp(0.0, 16.0);
        self.eye_height = self.eye_height.clamp(0.0, 4.0);
        self.head_gap = self.head_gap.clamp(0.0, 4.0);
        self
    }

    /// 写回磁盘。
    pub fn write(&self, path: &str) {
        match serde_json::to_string_pretty(self) {
            Ok(text) => {
                if let Err(err) = std::fs::write(path, text) {
                    log(
                        LogLevel::Warn,
                        &format!("headfx: 写入 {path} 失败: {err}"),
                    );
                }
            }
            Err(err) => log(
                LogLevel::Warn,
                &format!("headfx: 序列化配置失败: {err}"),
            ),
        }
    }
}
