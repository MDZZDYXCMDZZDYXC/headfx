//! `/headfx` command tree (alias `/hfx`).
//!
//! Layers:
//!
//! * **clip management** — `new` / `del` / `list` / `show` / `clear`
//! * **step editing** — `add` / `set` / `rm`
//! * **playback** — `play` / `once` / `stop`
//! * **admin** — `admin reload|stop|quota|info` (permission level >= 2)
//!
//! All text goes through [`Lang`], picked from the sender's client locale.

use pumpkin_plugin_api::command::{
    Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, CommandSuggestion,
    CommandSuggestions, ConsumedArgs, StringType, SuggestionRequest,
};
use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::commands::CommandSuggestionHandler;
use pumpkin_plugin_api::text::TextComponent;
use pumpkin_plugin_api::wit::pumpkin::plugin::command::{Number, PermissionLevel};
use pumpkin_plugin_api::{Player, Server};

use crate::lang::{Lang, QuotaKind};
use crate::model::Step;
use crate::particles;
use crate::store;

/// Command permission node; must use `<plugin>:<path>` (colon, not dot).
pub const PERM_NODE: &str = "headfx:command.use";

/// Particles per page in `/hfx particles`.
const PAGE_SIZE: usize = 24;

fn t(s: &str) -> TextComponent {
    TextComponent::text(s)
}

fn reply(sender: &CommandSender, msg: &str) {
    sender.send_message(t(&format!("[HeadFX] {msg}")));
}

fn fail(sender: &CommandSender, msg: &str) {
    sender.send_message(t(&format!("[HeadFX] × {msg}")));
}

/// Language of the sender (console falls back to English).
fn lang_of(sender: &CommandSender) -> Lang {
    sender
        .as_player()
        .map_or(Lang::En, |p| Lang::from_locale(&p.get_locale()))
}

fn arg_str(args: &ConsumedArgs, key: &str) -> Option<String> {
    match args.get_value(key) {
        Arg::Simple(v) | Arg::Msg(v) => Some(v),
        _ => None,
    }
}

fn arg_int(args: &ConsumedArgs, key: &str) -> Option<i64> {
    match args.get_value(key) {
        Arg::Num(Ok(Number::Int32(v))) => Some(i64::from(v)),
        Arg::Num(Ok(Number::Int64(v))) => Some(v),
        Arg::Num(Ok(Number::Float32(v))) => Some(v as i64),
        Arg::Num(Ok(Number::Float64(v))) => Some(v as i64),
        _ => None,
    }
}

fn arg_f64(args: &ConsumedArgs, key: &str) -> Option<f64> {
    match args.get_value(key) {
        Arg::Num(Ok(Number::Float64(v))) => Some(v),
        Arg::Num(Ok(Number::Float32(v))) => Some(f64::from(v)),
        Arg::Num(Ok(Number::Int32(v))) => Some(f64::from(v)),
        Arg::Num(Ok(Number::Int64(v))) => Some(v as f64),
        _ => None,
    }
}

/// Player context (profile is created on demand).
struct Ctx {
    uuid: String,
    is_op: bool,
}

fn player_ctx(sender: &CommandSender) -> Option<Ctx> {
    let player = sender.as_player()?;
    let uuid = player.get_id().to_string();
    let name = player.get_name();
    store::ensure_profile(&uuid, &name);
    Some(Ctx {
        is_op: sender.has_permission_level(PermissionLevel::Two),
        uuid,
    })
}

fn is_admin(sender: &CommandSender) -> bool {
    sender.has_permission_level(PermissionLevel::Two)
}

// ---------------------------------------------------------------------------
// Help
// ---------------------------------------------------------------------------

struct HelpHandler;

impl CommandHandler for HelpHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        reply(&sender, &lang.help());
        Ok(1)
    }
}

// ---------------------------------------------------------------------------
// Clip management
// ---------------------------------------------------------------------------

struct ListHandler;

impl CommandHandler for ListHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let body = {
            let guard = store::state();
            let Some(st) = guard.as_ref() else {
                fail(&sender, &lang.error(&store::Error::NotReady));
                return Ok(0);
            };
            let Some(profile) = st.data.players.get(&ctx.uuid) else {
                fail(&sender, &lang.error(&store::Error::NoProfile));
                return Ok(0);
            };
            let limits = store::limits(st, profile, ctx.is_op);
            let kind = if profile.quota.is_some() {
                QuotaKind::Custom
            } else if ctx.is_op {
                QuotaKind::Op
            } else {
                QuotaKind::Default
            };
            let mut text = lang.list_header(profile.clips.len(), limits.max_clips, kind);
            if profile.clips.is_empty() {
                text.push('\n');
                text.push_str(lang.list_empty());
            }
            for (i, clip) in profile.clips.iter().enumerate() {
                text.push('\n');
                text.push_str(&lang.list_item(
                    i + 1,
                    &clip.name,
                    clip.steps.len(),
                    clip.total_ticks(),
                    profile.active.as_deref() == Some(clip.name.as_str()),
                ));
            }
            text
        };
        reply(&sender, &body);
        Ok(1)
    }
}

struct NewHandler;

impl CommandHandler for NewHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let Some(raw) = arg_str(&args, "clip") else {
            fail(&sender, lang.missing_clip());
            return Ok(0);
        };
        match store::create_clip(&ctx.uuid, &raw, ctx.is_op) {
            Ok(name) => {
                store::save_if_changed();
                reply(&sender, &lang.clip_created(&name));
            }
            Err(err) => fail(&sender, &lang.error(&err)),
        }
        Ok(1)
    }
}

struct DelHandler;

impl CommandHandler for DelHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let Some(name) = arg_str(&args, "clip") else {
            fail(&sender, lang.missing_clip());
            return Ok(0);
        };
        let name = name.to_ascii_lowercase();
        match store::delete_clip(&ctx.uuid, &name) {
            Ok(()) => {
                store::save_if_changed();
                reply(&sender, &lang.clip_deleted(&name));
            }
            Err(err) => fail(&sender, &lang.error(&err)),
        }
        Ok(1)
    }
}

struct ShowHandler;

impl CommandHandler for ShowHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let Some(name) = arg_str(&args, "clip") else {
            fail(&sender, lang.missing_clip());
            return Ok(0);
        };
        let name = name.to_ascii_lowercase();
        let text = {
            let guard = store::state();
            let Some(st) = guard.as_ref() else {
                fail(&sender, &lang.error(&store::Error::NotReady));
                return Ok(0);
            };
            let Some(profile) = st.data.players.get(&ctx.uuid) else {
                fail(&sender, &lang.error(&store::Error::NoProfile));
                return Ok(0);
            };
            let Some(clip) = profile.clip(&name) else {
                fail(
                    &sender,
                    &lang.error(&store::Error::ClipNotFound(name.clone())),
                );
                return Ok(0);
            };
            let mut body = lang.show_header(
                &clip.name,
                clip.steps.len(),
                clip.total_ticks(),
                profile.active.as_deref() == Some(name.as_str()),
            );
            if clip.steps.is_empty() {
                body.push('\n');
                body.push_str(lang.show_empty());
            }
            for (i, step) in clip.steps.iter().enumerate() {
                body.push('\n');
                body.push_str(&lang.step_line(i + 1, step));
            }
            body
        };
        reply(&sender, &text);
        Ok(1)
    }
}

struct ClearHandler;

impl CommandHandler for ClearHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let Some(name) = arg_str(&args, "clip") else {
            fail(&sender, lang.missing_clip());
            return Ok(0);
        };
        let name = name.to_ascii_lowercase();
        match store::clear_clip(&ctx.uuid, &name) {
            Ok(()) => {
                store::save_if_changed();
                reply(&sender, &lang.clip_cleared(&name));
            }
            Err(err) => fail(&sender, &lang.error(&err)),
        }
        Ok(1)
    }
}

// ---------------------------------------------------------------------------
// Step editing
// ---------------------------------------------------------------------------

struct AddHandler;

impl CommandHandler for AddHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let (Some(clip), Some(particle), Some(duration)) = (
            arg_str(&args, "clip"),
            arg_str(&args, "particle"),
            arg_int(&args, "duration"),
        ) else {
            fail(&sender, lang.usage_add());
            return Ok(0);
        };
        let clip = clip.to_ascii_lowercase();
        let duration = u32::try_from(duration.max(1)).unwrap_or(1);
        let step = Step::new(particle.to_ascii_lowercase(), duration);
        match store::add_step(&ctx.uuid, &clip, step, ctx.is_op) {
            Ok(index) => {
                store::save_if_changed();
                reply(&sender, &lang.step_added(&clip, index));
            }
            Err(err) => fail(&sender, &lang.error(&err)),
        }
        Ok(1)
    }
}

struct RmHandler;

impl CommandHandler for RmHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let (Some(clip), Some(index)) = (arg_str(&args, "clip"), arg_int(&args, "index")) else {
            fail(&sender, lang.usage_rm());
            return Ok(0);
        };
        let clip = clip.to_ascii_lowercase();
        let index = usize::try_from(index.max(1)).unwrap_or(1);
        match store::remove_step(&ctx.uuid, &clip, index) {
            Ok(step) => {
                store::save_if_changed();
                let line = lang.step_line(index, &step);
                reply(&sender, &lang.step_removed(&line));
            }
            Err(err) => fail(&sender, &lang.error(&err)),
        }
        Ok(1)
    }
}

struct SetHandler;

impl CommandHandler for SetHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let (Some(clip), Some(index), Some(field), Some(value)) = (
            arg_str(&args, "clip"),
            arg_int(&args, "index"),
            arg_str(&args, "field"),
            arg_f64(&args, "value"),
        ) else {
            fail(&sender, lang.usage_set());
            return Ok(0);
        };
        let clip = clip.to_ascii_lowercase();
        let index = usize::try_from(index.max(1)).unwrap_or(1);
        match store::set_field(&ctx.uuid, &clip, index, &field, value) {
            Ok(()) => {
                store::save_if_changed();
                reply(
                    &sender,
                    &lang.step_field_set(index, &field.to_ascii_lowercase(), value),
                );
            }
            Err(err) => fail(&sender, &lang.error(&err)),
        }
        Ok(1)
    }
}

// ---------------------------------------------------------------------------
// Playback
// ---------------------------------------------------------------------------

struct PlayHandler;

impl CommandHandler for PlayHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let Some(name) = arg_str(&args, "clip") else {
            fail(&sender, lang.usage_play());
            return Ok(0);
        };
        let name = name.to_ascii_lowercase();
        match store::start(&ctx.uuid, &name, None) {
            Ok(steps) => {
                store::save_if_changed();
                reply(&sender, &lang.play_started(&name, steps));
            }
            Err(err) => fail(&sender, &lang.error(&err)),
        }
        Ok(1)
    }
}

struct OnceHandler;

impl CommandHandler for OnceHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        let Some(name) = arg_str(&args, "clip") else {
            fail(&sender, lang.usage_once());
            return Ok(0);
        };
        let name = name.to_ascii_lowercase();
        match store::start(&ctx.uuid, &name, Some(1)) {
            Ok(steps) => {
                store::save_if_changed();
                reply(&sender, &lang.once_started(&name, steps));
            }
            Err(err) => fail(&sender, &lang.error(&err)),
        }
        Ok(1)
    }
}

struct StopHandler;

impl CommandHandler for StopHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let Some(ctx) = player_ctx(&sender) else {
            fail(&sender, lang.player_only());
            return Ok(0);
        };
        if store::stop(&ctx.uuid) {
            store::save_if_changed();
            reply(&sender, lang.stopped());
        } else {
            reply(&sender, lang.nothing_playing());
        }
        Ok(1)
    }
}

// ---------------------------------------------------------------------------
// Particle list
// ---------------------------------------------------------------------------

struct ParticlesHandler;

impl CommandHandler for ParticlesHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        let names = particles::names();
        let pages = names.len().div_ceil(PAGE_SIZE).max(1);
        let page = arg_int(&args, "page")
            .and_then(|v| usize::try_from(v).ok())
            .unwrap_or(1)
            .clamp(1, pages);
        let start = (page - 1) * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(names.len());
        let list = names[start..end].join(", ");
        let next = if page < pages { page + 1 } else { 1 };
        reply(
            &sender,
            &lang.particles_page(page, pages, names.len(), &list, next),
        );
        Ok(1)
    }
}

// ---------------------------------------------------------------------------
// Admin
// ---------------------------------------------------------------------------

struct AdminReloadHandler;

impl CommandHandler for AdminReloadHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        if !is_admin(&sender) {
            fail(&sender, lang.admin_only());
            return Ok(0);
        }
        store::reload_config();
        let (profiles, clips, playing) = store::stats();
        reply(&sender, &lang.admin_reloaded(profiles, clips, playing));
        Ok(1)
    }
}

struct AdminStopHandler;

impl CommandHandler for AdminStopHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        if !is_admin(&sender) {
            fail(&sender, lang.admin_only());
            return Ok(0);
        }
        let Some(name) = arg_str(&args, "player") else {
            fail(&sender, lang.usage_admin_stop());
            return Ok(0);
        };
        match resolve_uuid(&server, &name) {
            Some(uuid) => {
                if store::stop(&uuid) {
                    store::save_if_changed();
                    reply(&sender, &lang.admin_stopped(&name));
                } else {
                    reply(&sender, &lang.admin_nothing_playing(&name));
                }
            }
            None => fail(&sender, &lang.player_not_found(&name)),
        }
        Ok(1)
    }
}

struct AdminQuotaHandler;

impl CommandHandler for AdminQuotaHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        if !is_admin(&sender) {
            fail(&sender, lang.admin_only());
            return Ok(0);
        }
        let (Some(name), Some(value)) = (arg_str(&args, "player"), arg_int(&args, "value")) else {
            fail(&sender, lang.usage_admin_quota());
            return Ok(0);
        };
        let Some(uuid) = resolve_uuid(&server, &name) else {
            fail(&sender, &lang.player_not_found(&name));
            return Ok(0);
        };
        store::ensure_profile(&uuid, &name);
        let quota = if value <= 0 {
            None
        } else {
            Some(usize::try_from(value).unwrap_or(0))
        };
        match store::set_quota(&uuid, quota) {
            Ok(()) => {
                store::save_if_changed();
                let msg = match quota {
                    Some(limit) => lang.admin_quota_set(&name, limit),
                    None => lang.admin_quota_reset(&name),
                };
                reply(&sender, &msg);
            }
            Err(err) => fail(&sender, &lang.error(&err)),
        }
        Ok(1)
    }
}

struct AdminInfoHandler;

impl CommandHandler for AdminInfoHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = lang_of(&sender);
        if !is_admin(&sender) {
            fail(&sender, lang.admin_only());
            return Ok(0);
        }
        let (profiles, clips, playing) = store::stats();
        let limits = {
            let guard = store::state();
            match guard.as_ref() {
                Some(st) => lang.limits_line(
                    st.cfg.max_clips,
                    st.cfg.max_steps,
                    st.cfg.max_clips_op,
                    st.cfg.max_steps_op,
                    st.cfg.max_count_per_step,
                    st.cfg.max_particles_per_tick,
                ),
                None => lang.error(&store::Error::NotReady),
            }
        };
        reply(&sender, &lang.admin_info(profiles, clips, playing, &limits));
        Ok(1)
    }
}

/// Resolve an online player first, then fall back to a stored (offline) profile.
fn resolve_uuid(server: &Server, name: &str) -> Option<String> {
    if let Some(player) = server.get_player_by_name(name) {
        let uuid = player.get_id().to_string();
        store::ensure_profile(&uuid, &player.get_name());
        return Some(uuid);
    }
    let guard = store::state();
    guard.as_ref().and_then(|st| st.data.uuid_by_name(name))
}

// ---------------------------------------------------------------------------
// Suggestions
// ---------------------------------------------------------------------------

fn narrow(request: &SuggestionRequest, candidates: &[&str]) -> CommandSuggestions {
    let input = &request.input;
    let cursor = (request.cursor as usize).min(input.len());
    let start = input[..cursor].rfind(' ').map_or(0, |i| i + 1);
    let prefix = input[start..cursor].to_ascii_lowercase();
    let values = candidates
        .iter()
        .filter(|c| c.to_ascii_lowercase().starts_with(&prefix))
        .map(|c| CommandSuggestion {
            value: (*c).to_string(),
            tooltip: None,
        })
        .collect();
    CommandSuggestions {
        start: start as u32,
        length: (cursor - start) as u32,
        values,
    }
}

/// Clip name suggestions for the sender.
struct ClipSuggestions;

impl CommandSuggestionHandler for ClipSuggestions {
    async fn suggest(
        &self,
        sender: CommandSender,
        _server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let Some(player) = sender.as_player() else {
            return narrow(&request, &[] as &[&str]);
        };
        let uuid = player.get_id().to_string();
        let names: Vec<String> = {
            let guard = store::state();
            guard
                .as_ref()
                .and_then(|st| st.data.players.get(&uuid))
                .map(|p| p.clips.iter().map(|c| c.name.clone()).collect())
                .unwrap_or_default()
        };
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        narrow(&request, &refs)
    }
}

/// Particle name suggestions.
struct ParticleSuggestions;

impl CommandSuggestionHandler for ParticleSuggestions {
    async fn suggest(
        &self,
        _sender: CommandSender,
        _server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let names = particles::names();
        narrow(&request, &names)
    }
}

/// Step field suggestions.
struct FieldSuggestions;

impl CommandSuggestionHandler for FieldSuggestions {
    async fn suggest(
        &self,
        _sender: CommandSender,
        _server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        narrow(
            &request,
            &[
                "count", "duration", "interval", "speed", "spread", "dx", "dy", "dz", "radius",
                "period", "phase",
            ],
        )
    }
}

/// Online player name suggestions (admin commands).
struct PlayerSuggestions;

impl CommandSuggestionHandler for PlayerSuggestions {
    async fn suggest(
        &self,
        _sender: CommandSender,
        server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let names: Vec<String> = server
            .get_all_players()
            .iter()
            .map(Player::get_name)
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        narrow(&request, &refs)
    }
}

// ---------------------------------------------------------------------------
// Command tree
// ---------------------------------------------------------------------------

const STR: ArgumentType = ArgumentType::String(StringType::SingleWord);
const INT: ArgumentType = ArgumentType::Integer((Some(1), None));
const NUM: ArgumentType = ArgumentType::Double((None, None));

/// Build the full command tree.
#[must_use]
pub fn build() -> Command {
    let names = ["headfx".to_string(), "hfx".to_string()];
    let desc = "Looping particle effects above your head";

    let clip_node = || CommandNode::argument("clip", &STR).suggest(ClipSuggestions);

    Command::new(&names, desc)
        .execute(HelpHandler)
        .then(CommandNode::literal("help").execute(HelpHandler))
        .then(CommandNode::literal("list").execute(ListHandler))
        .then(
            CommandNode::literal("new")
                .then(CommandNode::argument("clip", &STR).execute(NewHandler)),
        )
        .then(CommandNode::literal("del").then(clip_node().execute(DelHandler)))
        .then(CommandNode::literal("show").then(clip_node().execute(ShowHandler)))
        .then(CommandNode::literal("clear").then(clip_node().execute(ClearHandler)))
        .then(CommandNode::literal("play").then(clip_node().execute(PlayHandler)))
        .then(CommandNode::literal("once").then(clip_node().execute(OnceHandler)))
        .then(CommandNode::literal("stop").execute(StopHandler))
        .then(
            CommandNode::literal("add").then(
                clip_node().then(
                    CommandNode::argument("particle", &STR)
                        .suggest(ParticleSuggestions)
                        .then(CommandNode::argument("duration", &INT).execute(AddHandler)),
                ),
            ),
        )
        .then(
            CommandNode::literal("rm")
                .then(clip_node().then(CommandNode::argument("index", &INT).execute(RmHandler))),
        )
        .then(
            CommandNode::literal("set").then(
                clip_node().then(
                    CommandNode::argument("index", &INT).then(
                        CommandNode::argument("field", &STR)
                            .suggest(FieldSuggestions)
                            .then(CommandNode::argument("value", &NUM).execute(SetHandler)),
                    ),
                ),
            ),
        )
        .then(
            CommandNode::literal("particles")
                .execute(ParticlesHandler)
                .then(CommandNode::argument("page", &INT).execute(ParticlesHandler)),
        )
        .then(
            CommandNode::literal("admin")
                .then(CommandNode::literal("reload").execute(AdminReloadHandler))
                .then(
                    CommandNode::literal("stop").then(
                        CommandNode::argument("player", &STR)
                            .suggest(PlayerSuggestions)
                            .execute(AdminStopHandler),
                    ),
                )
                .then(
                    CommandNode::literal("quota").then(
                        CommandNode::argument("player", &STR)
                            .suggest(PlayerSuggestions)
                            .then(CommandNode::argument("value", &INT).execute(AdminQuotaHandler)),
                    ),
                )
                .then(CommandNode::literal("info").execute(AdminInfoHandler)),
        )
}
