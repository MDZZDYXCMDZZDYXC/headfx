# headfx — looping particle effects above the player's head

A **Pumpkin** (Rust Minecraft server) WASM plugin. Every player can build their own
particle "clips" with commands; the plugin loops them above the player's head,
tick by tick, and persists both clips and quotas.

```text
/headfx new hat            ─┐
/headfx add hat flame 40    ├─▶ clip "hat" (timeline: 3 steps / 120 ticks)
/headfx add hat end_rod 40  │
/headfx add hat heart 40   ─┘
/headfx play hat            ──▶ the plugin advances the timeline each tick and
                                emits at feet_y + 2.07
```

> 中文文档：[README.zh-CN.md](README.zh-CN.md)

## 0. Localization

| Item | Behaviour |
|---|---|
| Language selection | Client locale prefix: `zh*` → Simplified Chinese (including `zh_tw`, `zh_hk`), anything else → English |
| Where text is rendered | Server side; players need no resource pack |
| Console / RCON / command blocks | No locale, always fall back to English |
| Server log lines | Always English, so they blend with Pumpkin's own logs |
| Error strings | `store` returns typed errors only (`store::Error`); `lang` translates them, so a missing translation can never leak the other language |

Only **English / Simplified Chinese** ship today. Adding a language means adding one
`Lang` variant in `src/lang.rs`; the compiler then flags every method that needs text.

## 1. Why it is built this way

| Requirement | API reality | Approach |
|---|---|---|
| Particles above the head | Only `World::spawn_particle` / `Player::spawn_particles`; there is no entity that follows a player | Read the player position every tick and use `feet_y + eye_height(1.62) + head_gap(0.45)` as the anchor |
| Looping playback | No per-player tick callback, only `schedule_repeating_task` | One global 1-tick task walks online players; an in-memory `Playhead` holds each timeline position |
| Player-defined content | Command tree supports literals, arguments and suggestions | `/headfx` (alias `/hfx`) registered under the `headfx:command.use` permission node |
| Persistence | No KV store, only the plugin's private data folder | `players.json` (clips + current clip) and `config.json` (quotas); write on every change |
| Abuse control | Must not let players melt the server | Three quota layers plus a global per-tick particle budget |

## 2. Data model

A **clip** is a looping timeline made of **steps** joined end to end:

```
tick:  0        40       80       120
       ├─ step1 ─┼─ step2 ─┼─ step3 ─┤ ↺ back to 0
       flame     end_rod    heart
```

Fields of a step:

| Field | Meaning | Default | Range (default config) |
|---|---|---|---|
| `particle` | Particle name (`flame`, `drip_water`, …) | — | see `/hfx particles` |
| `duration` | Ticks this step occupies (20 ticks = 1 s) | — | 1 – 200 |
| `count` | Particles per emission | 3 | 1 – 16 |
| `interval` | Emit every N ticks inside the step | 2 | 1 – min(20, duration) |
| `dx/dy/dz` | Offset from the head anchor (blocks) | 0 | −4 – 4 |
| `spread` | Random spread radius | 0.25 | 0 – 2 |
| `speed` | Initial particle speed | 0 | 0 – 2 |
| `radius` | Orbit radius around the anchor (0 = static) | 0 | 0 – 4 |
| `period` | Ticks per full revolution | 40 | 4 – 1200 |
| `phase` | Starting angle of the orbit (degrees) | 0 | wraps at 360 |

Orbit motion uses a per-clip tick counter that keeps running across loop boundaries, so when
`duration` equals `period` the rotation is seamless (no jump at the end of each cycle).

`players.json`:

```json
{
  "version": 1,
  "players": {
    "069a79f4-44e9-4726-a5be-fca90e38aaf5": {
      "name": "Steve",
      "active": "hat",
      "quota": null,
      "clips": [
        {
          "name": "hat",
          "steps": [
            {"particle": "flame", "dx": 0.0, "dy": 0.0, "dz": 0.0,
             "count": 3, "duration": 40, "interval": 2, "speed": 0.0, "spread": 0.25}
          ]
        }
      ]
    }
  }
}
```

* `active` is persisted, so the effect resumes after a restart or reconnect
  (the timeline restarts from step 1).
* The playhead (current step and tick) is memory-only.

## 3. Commands

Prefix `/headfx`, alias `/hfx`. Everything except `admin` must be run by a player.

### Clip management

| Command | Description |
|---|---|
| `/hfx list` | List your clips, step counts, cycle length and quota usage |
| `/hfx new <name>` | Create an empty clip (1–16 chars: letters, digits, `_`, `-`) |
| `/hfx show <clip>` | Inspect every step |
| `/hfx del <clip>` | Delete a clip (stops it if it is playing) |
| `/hfx clear <clip>` | Drop all steps but keep the clip |

### Step editing

| Command | Description |
|---|---|
| `/hfx add <clip> <particle> <duration_ticks>` | Append a step (other fields take defaults) |
| `/hfx set <clip> <step> <field> <value>` | Fields: `count` `duration` `interval` `speed` `spread` `dx` `dy` `dz` `radius` `period` `phase` |
| `/hfx rm <clip> <step>` | Remove a step (1-based index) |

### Playback

| Command | Description |
|---|---|
| `/hfx play <clip>` | Loop it |
| `/hfx once <clip>` | Play a single cycle, then stop (preview) |
| `/hfx stop` | Stop the effect |

### Admin (permission level ≥ 2)

| Command | Description |
|---|---|
| `/hfx admin info` | Profile / clip / playing counts plus current quotas |
| `/hfx admin reload` | Re-read `config.json` |
| `/hfx admin stop <player>` | Force-stop a player (offline players included) |
| `/hfx admin quota <player> <limit>` | Per-player clip limit; `0` restores the default |

### Command permissions

Every command is registered under the `headfx:command.use` node (default: `allow`). The
`admin` subcommands additionally require permission level ≥ 2 at runtime.

| Command | Permission | Description |
|---|---|---|
| `/headfx`, `/hfx` | `headfx:command.use` | Looping particle effects above your head |
| `/hfx help` | `headfx:command.use` | Show the command overview |
| `/hfx list` | `headfx:command.use` | List your clips with step counts, cycle length and quota usage |
| `/hfx new <name>` | `headfx:command.use` | Create a new empty clip |
| `/hfx del <clip>` | `headfx:command.use` | Delete one of your clips |
| `/hfx show <clip>` | `headfx:command.use` | Show every step of a clip |
| `/hfx clear <clip>` | `headfx:command.use` | Remove all steps from a clip |
| `/hfx add <clip> <particle> <duration_ticks>` | `headfx:command.use` | Append a step to a clip (20 ticks = 1 second) |
| `/hfx set <clip> <step> <field> <value>` | `headfx:command.use` | Change one numeric field of a step |
| `/hfx rm <clip> <step>` | `headfx:command.use` | Remove a step from a clip |
| `/hfx play <clip>` | `headfx:command.use` | Loop a clip above your head |
| `/hfx once <clip>` | `headfx:command.use` | Play a clip a single time (preview) |
| `/hfx stop` | `headfx:command.use` | Stop your head effect |
| `/hfx particles [page]` | `headfx:command.use` | List available particle names |
| `/hfx admin info` | `headfx:command.use` + op level 2 | Show profile, clip and playback counts plus current quotas |
| `/hfx admin reload` | `headfx:command.use` + op level 2 | Reload `config.json` |
| `/hfx admin stop <player>` | `headfx:command.use` + op level 2 | Force-stop another player's effect |
| `/hfx admin quota <player> <limit>` | `headfx:command.use` + op level 2 | Set a per-player clip limit; `0` restores the default |

### Example: a halo circling above the head

```bash
/hfx new ring
/hfx add ring end_rod 24
/hfx set ring 1 radius 1.1
/hfx set ring 1 period 24
/hfx set ring 1 interval 1
/hfx set ring 1 count 1
/hfx set ring 1 spread 0.03
/hfx set ring 1 dy 0.25
/hfx play ring
```

`period 24` = 1.2 s per revolution; `interval 1` emits on every tick, so the ring is sampled
every 15°. Lower `period` to spin faster, raise `radius` to widen the halo.

### Example: a three-step loop

```bash
/hfx new hat
/hfx add hat flame 40
/hfx set hat 1 dy 0.2
/hfx set hat 1 count 4
/hfx add hat end_rod 40
/hfx add hat heart 40
/hfx set hat 3 dy 0.5
/hfx set hat 3 interval 4
/hfx play hat
```

## 4. Abuse control (three quota layers + a budget)

`config.json` (generated on first load):

```json
{
  "max_clips": 3,
  "max_clips_op": 8,
  "max_steps": 8,
  "max_steps_op": 16,
  "max_count_per_step": 16,
  "max_duration_ticks": 200,
  "max_interval_ticks": 20,
  "max_particles_per_tick": 256,
  "max_offset": 4.0,
  "eye_height": 1.62,
  "head_gap": 0.45,
  "save_on_change": true
}
```

| Layer | Controls | Applies to |
|---|---|---|
| `max_clips` / `max_clips_op` | Clips per player | Regular players / operators |
| `profile.quota` | Per-player override | Set by `/hfx admin quota`, wins over both above |
| `max_steps` / `max_steps_op` | Steps per clip | Regular players / operators |
| `max_count_per_step` | Particles per emission | Everyone |
| `max_particles_per_tick` | Server-wide particle budget per tick | Everyone (excess players skip that tick) |

Resolution order:

1. A per-player `quota`, when present, is the only clip limit;
2. otherwise permission level ≥ 2 uses `*_op`, everyone else the default;
3. exceeding a limit fails the command with the current usage, never silently truncates.

> Budget reference: one player at `count 4` / `interval 2` costs about 2 particles per tick.
> Fifty players playing at once is roughly 100 particles per tick, well under the default 256.

## 5. Build and deploy

Requires a Rust toolchain with the `wasm32-wasip3` target (Rust 1.100+).

```bash
rustup target add wasm32-wasip3
cd headfx
cargo build --release            # .cargo/config.toml already targets wasm32-wasip3
```

Artifact: `target/wasm32-wasip3/release/headfx.wasm` (~650 KB).

Deploy:

```bash
cp target/wasm32-wasip3/release/headfx.wasm <server>/plugins/headfx.wasm
```

Grant only the file permissions this plugin needs in `pumpkin.toml`:

```toml
[plugins.overrides.headfx]
allowed_permissions = ["fs.read.data", "fs.write.data"]
max_memory_mb = 64
```

No network access and no environment variables are required.

## 6. Layout

```
headfx/
├── .cargo/config.toml     # target = wasm32-wasip3
├── Cargo.toml
├── README.md              # English (this file)
├── README.zh-CN.md        # 简体中文
└── src/
    ├── lib.rs             # plugin entry, per-tick loop, join/leave events
    ├── command.rs         # /hfx command tree, argument parsing, suggestions
    ├── store.rs           # global state, persistence, quota checks, timeline
    ├── model.rs           # Clip / Step / Profile / Playhead
    ├── lang.rs            # En/Zh text and error translation
    ├── config.rs          # config.json
    └── particles.rs       # particle name → Particle enum (~128 entries)
```

## 7. Known limitations

1. **No attached entity** — particles are emitted at the player's position each tick, so
   fast movement (elytra, teleports) lags by up to one tick. It looks right, but it is not
   physically bound to the entity.
2. **`block` / `item` particles are rejected** — the WIT enum carries no block/item data.
3. **No custom colors** — `dust` and friends use the client default color.
4. **Budget exhaustion drops, it does not queue** — once `max_particles_per_tick` is spent,
   the remaining players skip that tick and their timelines pause, so heavy load may cause
   slight desync.
5. **Restarts rewind** — the active clip name is persisted, the playback position is not.
6. **Editing the active clip restarts it** — `add` / `rm` / `clear` send the timeline back to step 1.
7. **Two languages only** — English and Simplified Chinese; `zh_tw` / `zh_hk` fall back to
   Simplified Chinese, all other locales to English.
8. **Orbits are horizontal only** — the angle rotates around the Y axis; tilted ring planes are
   not supported yet.

## 8. Possible extensions

* Use `TextDisplay` / `BlockDisplay` entities for truly attached effects (the API exposes a `display` module);
* Clip export/import (`/hfx export` as JSON text) for sharing;
* Playback speed multiplier, random steps, conditional visibility (only while sneaking/sprinting);
* Turn `max_clips` into permission nodes instead of global config for tighter per-rank control.
