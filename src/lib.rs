//! # headfx — 玩家头顶循环粒子特效
//!
//! 每位玩家可以创建若干「片段」，每个片段是一条由若干步骤组成的循环时间线：
//! 每一步规定粒子种类、相对头顶的位置、粒子数量、发射间隔与持续 tick。
//! 插件每个 tick 推进所有在线玩家的时间线，并在其头顶发射粒子。
//!
//! 关键约束（由 Pumpkin 插件 API 决定）：
//!
//! * **没有逐玩家 tick 回调** → 用一个 1 tick 周期的全局任务遍历在线玩家；
//! * **没有内置 KV 存储** → 用 `fs.read.data` / `fs.write.data` 读写插件私有目录下的
//!   `players.json` / `config.json`；
//! * **粒子接口无颜色参数** → `dust` 等只能使用默认颜色，`block` / `item` 直接拒绝；
//! * **宿主调用不能与插件状态锁重叠** → 每 tick 先在锁内算出「要发射什么」，
//!   再在锁外调用 `World::spawn_particle`。

mod command;
mod config;
mod lang;
mod model;
mod particles;
mod store;

use pumpkin_plugin_api::events::{
    EventHandler, EventPriority, EventRef, PlayerJoinEvent, PlayerLeaveEvent,
};
use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::permission::{Permission, PermissionDefault};
use pumpkin_plugin_api::permissions::{FS_READ_DATA, FS_WRITE_DATA};
use pumpkin_plugin_api::scheduler::schedule_repeating_task;
use pumpkin_plugin_api::{Context, Plugin, PluginMetadata, Server, register_plugin};

struct HeadFx;

impl Plugin for HeadFx {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "headfx".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["WorkBuddy".into()],
            description:
                "玩家头顶循环粒子特效：每人可自建片段，配额可控 / Per-player looping head particles"
                    .into(),
            dependencies: Vec::new(),
            permissions: vec![FS_READ_DATA.to_string(), FS_WRITE_DATA.to_string()],
        }
    }

    async fn on_load(&self, context: Context) -> pumpkin_plugin_api::Result<()> {
        context.register_permission(&Permission {
            node: command::PERM_NODE.to_string(),
            description: "Use HeadFX commands to play particle effects above your head".to_string(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        })?;

        store::init(&context.get_data_folder());
        context
            .register_command(command::build(), command::PERM_NODE.to_string())
            .await;

        context.register_event_handler::<PlayerJoinEvent, _>(
            JoinHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerLeaveEvent, _>(
            LeaveHandler,
            EventPriority::Normal,
            false,
        );

        // 每 tick 推进一次时间线。20 tick = 1 秒。
        schedule_repeating_task(1, 1, |server| async move {
            tick(&server).await;
        });

        log(
            LogLevel::Info,
            "headfx loaded: /hfx play <clip> starts the effect, /hfx help for usage",
        );
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> pumpkin_plugin_api::Result<()> {
        store::save();
        *store::state() = None;
        log(LogLevel::Info, "headfx unloaded, player clips saved");
        Ok(())
    }
}

register_plugin!(HeadFx);

/// 每 tick 一次：推进所有在线玩家的时间线并在头顶发射粒子。
///
/// 锁的边界很重要：`plan_tick` 只在内部持锁，返回后立刻释放；
/// 之后的 `get_position` / `get_world` / `spawn_particle` 都是宿主调用，
/// 绝不能与插件状态锁交叉持有（否则宿主会判定同步重入并销毁插件）。
async fn tick(server: &Server) {
    let players = server.get_all_players();
    if players.is_empty() {
        return;
    }

    let (mut budget, eye_height, head_gap) = {
        let guard = store::state();
        match guard.as_ref() {
            Some(st) => (
                st.cfg.max_particles_per_tick,
                st.cfg.eye_height,
                st.cfg.head_gap,
            ),
            None => return,
        }
    };
    if budget <= 0 {
        return;
    }

    for player in players {
        if budget <= 0 {
            break;
        }
        let uuid = player.get_id().to_string();
        let Some(emits) = store::plan_tick(&uuid, &mut budget) else {
            continue;
        };
        let (x, y, z) = player.get_position();
        let base_y = y + eye_height + head_gap;
        let world = player.get_world();
        for emit in emits {
            world.spawn_particle(
                emit.particle,
                (x + emit.dx, base_y + emit.dy, z + emit.dz),
                (emit.spread, emit.spread, emit.spread),
                emit.speed as f32,
                emit.count,
            );
        }
    }
}

/// 玩家加入：确保档案存在（片段名与配额会随档案持久化）。
struct JoinHandler;

impl EventHandler<PlayerJoinEvent> for JoinHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(data) = event.get() else {
            return;
        };
        let uuid = data.player.get_id().to_string();
        let name = data.player.get_name();
        if store::ensure_profile(&uuid, &name) {
            store::save();
        }
    }
}

/// 玩家离开：丢弃内存里的播放头并落盘。
///
/// `active` 片段名已写进存档，玩家重新上线时时间线会从第一步重新开始播放。
struct LeaveHandler;

impl EventHandler<PlayerLeaveEvent> for LeaveHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(data) = event.get() else {
            return;
        };
        let uuid = data.player.get_id().to_string();
        store::forget_runtime(&uuid);
        store::save();
    }
}
