//! Localization: English and Simplified Chinese.
//!
//! The language is chosen from the client-reported locale (`zh*` → Chinese,
//! everything else → English). All text is rendered server-side, so players do
//! not need a resource pack. Console / RCON senders have no locale and fall back
//! to English.

use crate::model::Step;
use crate::store::Error;

/// Quota source shown next to the clip counter.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QuotaKind {
    /// Configured default for regular players.
    Default,
    /// Configured default for operators.
    Op,
    /// Overridden per player by an admin.
    Custom,
}

/// Active language.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    /// English.
    En,
    /// Simplified Chinese.
    Zh,
}

impl Lang {
    /// Pick a language from a client locale string.
    #[must_use]
    pub fn from_locale(locale: &str) -> Lang {
        if locale.starts_with("zh") {
            Lang::Zh
        } else {
            Lang::En
        }
    }

    fn pick(&self, en: &'static str, zh: &'static str) -> &'static str {
        match self {
            Lang::En => en,
            Lang::Zh => zh,
        }
    }

    // -----------------------------------------------------------------
    // Help and usage
    // -----------------------------------------------------------------

    /// Full command overview.
    #[must_use]
    pub fn help(&self) -> String {
        match self {
            Lang::En => "\
                HeadFX — looping particle effects above your head\n\
                /hfx list — my clips\n\
                /hfx new <name> — create a clip\n\
                /hfx add <clip> <particle> <duration_ticks> — append a step (20 ticks = 1s)\n\
                /hfx set <clip> <step> <field> <value> — fields: count duration interval speed spread dx dy dz radius period phase\n\
                /hfx rm <clip> <step> — remove a step\n\
                /hfx show <clip> — inspect steps\n\
                /hfx clear <clip> — drop all steps\n\
                /hfx play <clip> — loop it\n\
                /hfx once <clip> — play a single cycle\n\
                /hfx stop — stop\n\
                /hfx del <clip> — delete the clip\n\
                /hfx particles [page] — particle list"
                .to_string(),
            Lang::Zh => "\
                头顶粒子特效（循环播放你自建的粒子片段）\n\
                /hfx list — 我的片段\n\
                /hfx new <名称> — 新建片段\n\
                /hfx add <片段> <粒子> <持续tick> — 追加一步（20tick=1秒）\n\
                /hfx set <片段> <序号> <字段> <值> — 字段：count duration interval speed spread dx dy dz radius period phase\n\
                /hfx rm <片段> <序号> — 删除一步\n\
                /hfx show <片段> — 查看步骤\n\
                /hfx clear <片段> — 清空步骤\n\
                /hfx play <片段> — 循环播放\n\
                /hfx once <片段> — 只播一轮\n\
                /hfx stop — 停止\n\
                /hfx del <片段> — 删除片段\n\
                /hfx particles [页码] — 粒子清单"
                .to_string(),
        }
    }

    /// Player-only guard.
    #[must_use]
    pub fn player_only(&self) -> &'static str {
        self.pick(
            "This command can only be run by a player.",
            "该命令只能由玩家执行",
        )
    }

    /// Admin guard.
    #[must_use]
    pub fn admin_only(&self) -> &'static str {
        self.pick(
            "Requires operator permission (permission level >= 2).",
            "需要管理员权限（权限等级 ≥ 2）",
        )
    }

    /// Missing clip name.
    #[must_use]
    pub fn missing_clip(&self) -> &'static str {
        self.pick("Missing clip name.", "缺少片段名")
    }

    /// `/hfx add` usage.
    #[must_use]
    pub fn usage_add(&self) -> &'static str {
        self.pick(
            "Usage: /hfx add <clip> <particle> <duration_ticks>",
            "用法：/hfx add <片段> <粒子> <持续tick>",
        )
    }

    /// `/hfx rm` usage.
    #[must_use]
    pub fn usage_rm(&self) -> &'static str {
        self.pick(
            "Usage: /hfx rm <clip> <step>",
            "用法：/hfx rm <片段> <序号>",
        )
    }

    /// `/hfx set` usage.
    #[must_use]
    pub fn usage_set(&self) -> &'static str {
        self.pick(
            "Usage: /hfx set <clip> <step> <field> <value> (fields: count duration interval speed spread dx dy dz radius period phase)",
            "用法：/hfx set <片段> <序号> <字段> <值>（字段：count duration interval speed spread dx dy dz radius period phase）",
        )
    }

    /// `/hfx play` usage.
    #[must_use]
    pub fn usage_play(&self) -> &'static str {
        self.pick("Usage: /hfx play <clip>", "用法：/hfx play <片段>")
    }

    /// `/hfx once` usage.
    #[must_use]
    pub fn usage_once(&self) -> &'static str {
        self.pick("Usage: /hfx once <clip>", "用法：/hfx once <片段>")
    }

    /// `/hfx admin stop` usage.
    #[must_use]
    pub fn usage_admin_stop(&self) -> &'static str {
        self.pick(
            "Usage: /hfx admin stop <player>",
            "用法：/hfx admin stop <玩家>",
        )
    }

    /// `/hfx admin quota` usage.
    #[must_use]
    pub fn usage_admin_quota(&self) -> &'static str {
        self.pick(
            "Usage: /hfx admin quota <player> <limit, 0 restores the default>",
            "用法：/hfx admin quota <玩家> <片段上限，0 表示恢复默认>",
        )
    }

    /// Player not found (admin commands).
    #[must_use]
    pub fn player_not_found(&self, name: &str) -> String {
        match self {
            Lang::En => format!("Player `{name}` not found."),
            Lang::Zh => format!("找不到玩家 `{name}`"),
        }
    }

    // -----------------------------------------------------------------
    // Clip management
    // -----------------------------------------------------------------

    /// Clip list header with quota usage.
    #[must_use]
    pub fn list_header(&self, cur: usize, max: usize, kind: QuotaKind) -> String {
        match (self, kind) {
            (Lang::En, QuotaKind::Default) => {
                format!("Clips {cur}/{max} (default quota):")
            }
            (Lang::En, QuotaKind::Op) => format!("Clips {cur}/{max} (operator quota):"),
            (Lang::En, QuotaKind::Custom) => format!("Clips {cur}/{max} (custom quota):"),
            (Lang::Zh, QuotaKind::Default) => format!("片段 {cur}/{max}（默认配额）："),
            (Lang::Zh, QuotaKind::Op) => format!("片段 {cur}/{max}（管理员配额）："),
            (Lang::Zh, QuotaKind::Custom) => format!("片段 {cur}/{max}（单独配额）："),
        }
    }

    /// Hint shown when the player has no clips.
    #[must_use]
    pub fn list_empty(&self) -> &'static str {
        self.pick(
            "  (none yet — /hfx new <name>)",
            "（还没有片段，先 /hfx new <名称>）",
        )
    }

    /// One line of the clip list.
    #[must_use]
    pub fn list_item(
        &self,
        index: usize,
        name: &str,
        steps: usize,
        ticks: u64,
        playing: bool,
    ) -> String {
        let mark = match (self, playing) {
            (Lang::En, true) => " [playing]",
            (Lang::En, false) => "",
            (Lang::Zh, true) => " [播放中]",
            (Lang::Zh, false) => "",
        };
        match self {
            Lang::En => format!(
                "{index}. {name}  {steps} step(s) / {ticks}t{mark}"
            ),
            Lang::Zh => format!(
                "{index}. {name}  {steps} 步 / {ticks}t{mark}"
            ),
        }
    }

    /// Clip detail header.
    #[must_use]
    pub fn show_header(&self, name: &str, steps: usize, ticks: u64, playing: bool) -> String {
        match self {
            Lang::En => format!(
                "Clip `{name}`: {steps} step(s) / {ticks}t per cycle{}",
                if playing { " [playing]" } else { "" }
            ),
            Lang::Zh => format!(
                "片段 `{name}`：{steps} 步 / 一轮 {ticks}t{}",
                if playing { " [播放中]" } else { "" }
            ),
        }
    }

    /// Shown when a clip has no steps.
    #[must_use]
    pub fn show_empty(&self) -> &'static str {
        self.pick("  (no steps yet)", "  （还没有步骤）")
    }

    /// One step of a clip.
    #[must_use]
    pub fn step_line(&self, index: usize, step: &Step) -> String {
        let orbit = if step.orbits() {
            match self {
                Lang::En => format!(
                    ", orbit r{radius:.1}/{period}t at {phase:.0}deg",
                    radius = step.radius,
                    period = step.period,
                    phase = step.phase
                ),
                Lang::Zh => format!(
                    "，环绕 r{radius:.1}/{period}t 相位{phase:.0}°",
                    radius = step.radius,
                    period = step.period,
                    phase = step.phase
                ),
            }
        } else {
            String::new()
        };
        match self {
            Lang::En => format!(
                "{index}. {} x{} / {}t every {}t  offset({:.1},{:.1},{:.1}) spread{:.2} speed{:.2}{orbit}",
                step.particle,
                step.count,
                step.duration,
                step.interval,
                step.dx,
                step.dy,
                step.dz,
                step.spread,
                step.speed
            ),
            Lang::Zh => format!(
                "{index}. {} x{} / {}t 间隔{}t 偏移({:.1},{:.1},{:.1}) 扩散{:.2} 速度{:.2}{orbit}",
                step.particle,
                step.count,
                step.duration,
                step.interval,
                step.dx,
                step.dy,
                step.dz,
                step.spread,
                step.speed
            ),
        }
    }

    /// Clip created.
    #[must_use]
    pub fn clip_created(&self, name: &str) -> String {
        match self {
            Lang::En => format!("Created clip `{name}`. Next: /hfx add {name} flame 40"),
            Lang::Zh => format!("已创建片段 `{name}`，下一步 /hfx add {name} flame 40"),
        }
    }

    /// Clip deleted.
    #[must_use]
    pub fn clip_deleted(&self, name: &str) -> String {
        match self {
            Lang::En => format!("Deleted clip `{name}`."),
            Lang::Zh => format!("已删除片段 `{name}`"),
        }
    }

    /// Clip cleared.
    #[must_use]
    pub fn clip_cleared(&self, name: &str) -> String {
        match self {
            Lang::En => format!("Removed all steps from `{name}`."),
            Lang::Zh => format!("已清空片段 `{name}` 的全部步骤"),
        }
    }

    // -----------------------------------------------------------------
    // Step editing
    // -----------------------------------------------------------------

    /// Step appended.
    #[must_use]
    pub fn step_added(&self, clip: &str, index: usize) -> String {
        match self {
            Lang::En => format!(
                "Appended step {index} to `{clip}`. Tune it with /hfx set {clip} {index} count 4, then /hfx play {clip}."
            ),
            Lang::Zh => format!(
                "已向 `{clip}` 追加第 {index} 步，用 /hfx set {clip} {index} count 4 调整粒子量，/hfx play {clip} 开始播放"
            ),
        }
    }

    /// Step removed.
    #[must_use]
    pub fn step_removed(&self, line: &str) -> String {
        match self {
            Lang::En => format!("Removed: {line}"),
            Lang::Zh => format!("已删除：{line}"),
        }
    }

    /// A step field was changed.
    #[must_use]
    pub fn step_field_set(&self, index: usize, field: &str, value: f64) -> String {
        let is_int = matches!(field, "count" | "duration" | "interval");
        match (self, is_int) {
            (Lang::En, true) => format!("Step {index} {field} = {}", value.round() as i64),
            (Lang::En, false) => format!("Step {index} {field} = {value:.2}"),
            (Lang::Zh, true) => format!("第{index}步 {field} = {}", value.round() as i64),
            (Lang::Zh, false) => format!("第{index}步 {field} = {value:.2}"),
        }
    }

    // -----------------------------------------------------------------
    // Playback
    // -----------------------------------------------------------------

    /// Looping started.
    #[must_use]
    pub fn play_started(&self, name: &str, steps: usize) -> String {
        match self {
            Lang::En => format!("Looping `{name}` ({steps} step(s)). /hfx stop to stop."),
            Lang::Zh => format!("开始循环播放 `{name}`（{steps} 步），/hfx stop 停止"),
        }
    }

    /// Single cycle started.
    #[must_use]
    pub fn once_started(&self, name: &str, steps: usize) -> String {
        match self {
            Lang::En => format!("Playing `{name}` once ({steps} step(s))."),
            Lang::Zh => format!("单次播放 `{name}`（{steps} 步）"),
        }
    }

    /// Playback stopped.
    #[must_use]
    pub fn stopped(&self) -> &'static str {
        self.pick("Effect stopped.", "已停止头顶特效")
    }

    /// Nothing was playing.
    #[must_use]
    pub fn nothing_playing(&self) -> &'static str {
        self.pick("Nothing is playing right now.", "当前没有正在播放的特效")
    }

    // -----------------------------------------------------------------
    // Particle list
    // -----------------------------------------------------------------

    /// Paginated particle list.
    #[must_use]
    pub fn particles_page(
        &self,
        page: usize,
        pages: usize,
        total: usize,
        list: &str,
        next: usize,
    ) -> String {
        match self {
            Lang::En => format!(
                "Particles page {page}/{pages} ({total} total): {list}\nNext: /hfx particles {next}"
            ),
            Lang::Zh => format!(
                "粒子 {page}/{pages} 页（共 {total} 种）：{list}\n/hfx particles {next} 下一页"
            ),
        }
    }

    // -----------------------------------------------------------------
    // Admin
    // -----------------------------------------------------------------

    /// Config reloaded.
    #[must_use]
    pub fn admin_reloaded(&self, profiles: usize, clips: usize, playing: usize) -> String {
        match self {
            Lang::En => format!(
                "Config reloaded ({profiles} profile(s) / {clips} clip(s) / {playing} playing)."
            ),
            Lang::Zh => format!(
                "配置已重新载入（档案 {profiles} 位 / 片段 {clips} 个 / 播放中 {playing}）"
            ),
        }
    }

    /// Admin stopped someone's effect.
    #[must_use]
    pub fn admin_stopped(&self, name: &str) -> String {
        match self {
            Lang::En => format!("Stopped the effect of {name}."),
            Lang::Zh => format!("已停止 {name} 的头顶特效"),
        }
    }

    /// Admin stop found nothing to stop.
    #[must_use]
    pub fn admin_nothing_playing(&self, name: &str) -> String {
        match self {
            Lang::En => format!("{name} has no active effect."),
            Lang::Zh => format!("{name} 当前没有正在播放的特效"),
        }
    }

    /// Per-player quota updated.
    #[must_use]
    pub fn admin_quota_set(&self, name: &str, limit: usize) -> String {
        match self {
            Lang::En => format!("{name}: clip limit set to {limit}."),
            Lang::Zh => format!("{name}: 配额已设为 {limit} 个片段"),
        }
    }

    /// Per-player quota cleared.
    #[must_use]
    pub fn admin_quota_reset(&self, name: &str) -> String {
        match self {
            Lang::En => format!("{name}: default clip limit restored."),
            Lang::Zh => format!("{name}: 已恢复默认配额"),
        }
    }

    /// Admin overview.
    #[must_use]
    pub fn admin_info(
        &self,
        profiles: usize,
        clips: usize,
        playing: usize,
        limits: &str,
    ) -> String {
        match self {
            Lang::En => format!(
                "Profiles {profiles} / clips {clips} / playing {playing}\nLimits: {limits}"
            ),
            Lang::Zh => format!(
                "档案 {profiles} 位 / 片段 {clips} 个 / 播放中 {playing}\n配额：{limits}"
            ),
        }
    }

    /// Quota summary line used by `/hfx admin info`.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn limits_line(
        &self,
        clips: usize,
        steps: usize,
        op_clips: usize,
        op_steps: usize,
        count: i32,
        per_tick: i32,
    ) -> String {
        match self {
            Lang::En => format!(
                "players {clips} clips/{steps} steps, ops {op_clips}/{op_steps}; {count} particles per step; cap {per_tick} per tick"
            ),
            Lang::Zh => format!(
                "普通 {clips} 片段/{steps} 步，OP {op_clips} 片段/{op_steps} 步；单步 {count} 粒子；每 tick 上限 {per_tick}"
            ),
        }
    }

    // -----------------------------------------------------------------
    // Errors
    // -----------------------------------------------------------------

    /// Translate a business error.
    #[must_use]
    pub fn error(&self, err: &Error) -> String {
        match (self, err) {
            (Lang::En, Error::NotReady) => {
                "The plugin is still loading, try again in a moment.".to_string()
            }
            (Lang::Zh, Error::NotReady) => "插件尚未完成初始化，请稍后再试".to_string(),

            (Lang::En, Error::NoProfile) => "No data found for you.".to_string(),
            (Lang::Zh, Error::NoProfile) => "找不到你的片段数据".to_string(),

            (Lang::En, Error::ClipNotFound(name)) => format!("Clip `{name}` does not exist."),
            (Lang::Zh, Error::ClipNotFound(name)) => format!("片段 `{name}` 不存在"),

            (Lang::En, Error::ClipExists(name)) => format!("Clip `{name}` already exists."),
            (Lang::Zh, Error::ClipExists(name)) => format!("片段 `{name}` 已存在"),

            (Lang::En, Error::ClipLimit { max, cur }) => format!(
                "Clip limit reached ({cur}/{max}). Delete a clip first."
            ),
            (Lang::Zh, Error::ClipLimit { max, cur }) => format!(
                "片段数量已达上限 {max}（当前 {cur}），请先删除不用的片段"
            ),

            (Lang::En, Error::StepLimit { name, max }) => {
                format!("Clip `{name}` reached the step limit ({max}). Delete a step first.")
            }
            (Lang::Zh, Error::StepLimit { name, max }) => {
                format!("片段 `{name}` 的步骤已达上限 {max}，请先删除旧步骤")
            }

            (Lang::En, Error::BadClipName) => {
                "Clip name must be 1-16 chars: letters, digits, `_` or `-`.".to_string()
            }
            (Lang::Zh, Error::BadClipName) => {
                "片段名需为 1~16 个字符，只能包含字母、数字、下划线和短横线".to_string()
            }

            (Lang::En, Error::UnknownParticle(p)) => {
                format!("Unknown particle `{p}`. Run /hfx particles for the list.")
            }
            (Lang::Zh, Error::UnknownParticle(p)) => {
                format!("未知粒子 `{p}`，可用粒子见 /hfx particles")
            }

            (Lang::En, Error::UnsupportedParticle) => {
                "Particles `block` / `item` need block or item data and are not supported."
                    .to_string()
            }
            (Lang::Zh, Error::UnsupportedParticle) => {
                "粒子 `block` / `item` 需要方块或物品数据，暂不支持".to_string()
            }

            (Lang::En, Error::CountRange { max }) => {
                format!("Particle count must be between 1 and {max}.")
            }
            (Lang::Zh, Error::CountRange { max }) => {
                format!("粒子数量需在 1~{max} 之间")
            }

            (Lang::En, Error::DurationRange { max }) => {
                format!("Duration must be 1-{max} ticks (20 ticks = 1s).")
            }
            (Lang::Zh, Error::DurationRange { max }) => {
                format!("持续 tick 需在 1~{max} 之间（20 tick = 1 秒）")
            }

            (Lang::En, Error::IntervalRange { max }) => {
                format!("Interval must be 1-{max} ticks.")
            }
            (Lang::Zh, Error::IntervalRange { max }) => {
                format!("间隔 tick 需在 1~{max} 之间")
            }

            (Lang::En, Error::IntervalTooLarge { duration }) => format!(
                "Interval cannot exceed the step duration ({duration}t). Raise duration first."
            ),
            (Lang::Zh, Error::IntervalTooLarge { duration }) => format!(
                "间隔不能大于本步持续（{duration}t），请先调大 duration"
            ),

            (Lang::En, Error::SpeedRange) => "Speed must be between 0 and 2.".to_string(),
            (Lang::Zh, Error::SpeedRange) => "速度需在 0~2 之间".to_string(),

            (Lang::En, Error::SpreadRange) => "Spread must be between 0 and 2.".to_string(),
            (Lang::Zh, Error::SpreadRange) => "扩散需在 0~2 之间".to_string(),

            (Lang::En, Error::OffsetRange { max }) => {
                format!("Offset must be between -{max} and {max}.")
            }
            (Lang::Zh, Error::OffsetRange { max }) => {
                format!("偏移需在 -{max}~{max} 之间")
            }

            (Lang::En, Error::RadiusRange { max }) => {
                format!("Orbit radius must be between 0 and {max}.")
            }
            (Lang::Zh, Error::RadiusRange { max }) => {
                format!("环绕半径需在 0~{max} 之间")
            }

            (Lang::En, Error::PeriodRange { min, max }) => {
                format!("Orbit period must be {min}-{max} ticks per revolution.")
            }
            (Lang::Zh, Error::PeriodRange { min, max }) => {
                format!("环绕周期需在 {min}~{max} tick 之间（一圈）")
            }

            (Lang::En, Error::UnknownField(field)) => format!(
                "Unknown field `{field}`. Available: count duration interval speed spread dx dy dz radius period phase."
            ),
            (Lang::Zh, Error::UnknownField(field)) => format!(
                "未知字段 `{field}`，可用：count duration interval speed spread dx dy dz radius period phase"
            ),

            (Lang::En, Error::IndexRange { max }) => {
                format!("Step index must be between 1 and {max}.")
            }
            (Lang::Zh, Error::IndexRange { max }) => {
                format!("序号需在 1~{max} 之间")
            }

            (Lang::En, Error::EmptyClip(name)) => {
                format!("Clip `{name}` has no steps yet. Add one: /hfx add {name} flame 40")
            }
            (Lang::Zh, Error::EmptyClip(name)) => {
                format!("片段 `{name}` 还没有步骤，先 /hfx add {name} flame 40")
            }
        }
    }
}
