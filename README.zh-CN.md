# headfx — 玩家头顶循环粒子特效

给 **Pumpkin**（Rust 版 Minecraft 服务端）用的 WASM 插件：每位玩家可以在自己头顶播放
自定义的粒子特效，特效由玩家自己用命令拼装成「片段」，插件逐 tick 循环播放，片段与
配额随档案持久化。

```text
/headfx new hat            ─┐
/headfx add hat flame 40    ├─▶ 片段 hat（时间线：3 步 / 120 tick）
/headfx add hat end_rod 40  │
/headfx add hat heart 40   ─┘
/headfx play hat            ──▶ 插件每 tick 推进时间线，在脚下 y+2.07 处发射粒子
```

> English documentation: [README.md](README.md)

## 〇、多语言

| 项目 | 行为 |
|---|---|
| 语言选择 | 按客户端上报的 locale 前缀：`zh*` → 简体中文（含 `zh_tw`、`zh_hk`），其余 → 英文 |
| 渲染位置 | 全部文案在服务端渲染，玩家不需要资源包 |
| 控制台 / RCON / 命令方块 | 没有 locale，统一回退英文 |
| 服务端日志 | 固定英文，便于与 Pumpkin 自身日志混排检索 |
| 错误文案 | `store` 层只返回结构化错误码（`store::Error`），由 `lang` 层翻译，避免漏翻时混入另一种语言 |

当前支持 **English / 简体中文** 两种。新增语言只需在 `src/lang.rs` 里给 `Lang` 加一个变体，
编译器会把所有需要补文案的方法标出来。

## 一、为什么这样实现

| 需求 | API 现实 | 采用的做法 |
|---|---|---|
| 头顶粒子 | 只有 `World::spawn_particle`、`Player::spawn_particles`，没有「跟着玩家走的实体」 | 每 tick 读一次玩家坐标，以 `脚底 y + eye_height(1.62) + head_gap(0.45)` 为锚点发射 |
| 循环播放 | 没有逐玩家 tick 回调，只有 `schedule_repeating_task` | 全局 1 tick 任务遍历在线玩家，用内存里的 `Playhead` 记录时间线进度 |
| 玩家自定义 | 命令树支持 literal / argument / suggestion | `/headfx`（别名 `/hfx`）挂在 `headfx:command.use` 权限节点下 |
| 持久化 | 无 KV 存储，只有插件私有目录 | `players.json`（片段 + 当前片段）与 `config.json`（配额），改动即落盘 |
| 数量控制 | 需要防止刷屏与 TPS 崩塌 | 三层配额：片段数、每片段步数、单步粒子数；外加每 tick 全服粒子预算 |

## 二、数据模型

**片段（Clip）** = 一条循环时间线，由若干 **步骤（Step）** 首尾相接：

```
tick:  0        40       80       120
       ├─ step1 ─┼─ step2 ─┼─ step3 ─┤ ↺ 回到 0
       flame     end_rod    heart
```

每个步骤的字段：

| 字段 | 含义 | 默认 | 范围（默认配置） |
|---|---|---|---|
| `particle` | 粒子名（`flame`、`drip_water`…） | — | 见 `/hfx particles` |
| `duration` | 本步占用 tick（20 tick = 1 秒） | — | 1 ~ 200 |
| `count` | 每次发射粒子数 | 3 | 1 ~ 16 |
| `interval` | 本步内每 N tick 发一次 | 2 | 1 ~ min(20, duration) |
| `dx/dy/dz` | 相对头顶锚点的偏移（格） | 0 | -4 ~ 4 |
| `spread` | 粒子随机扩散半径 | 0.25 | 0 ~ 2 |
| `speed` | 粒子初速度 | 0 | 0 ~ 2 |
| `radius` | 环绕半径（0 = 不环绕） | 0 | 0 ~ 4 |
| `period` | 环绕一圈的 tick 数 | 40 | 4 ~ 1200 |
| `phase` | 环绕起始相位（度） | 0 | 超过 360 自动归零 |

环绕角度基于一个**跨循环递增**的 tick 计数，因此当 `duration` 与 `period` 相等时，
每轮循环衔接处不会出现角度跳变，转动是连续的。

`players.json`：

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

* `active` 持久化 → 服务器重启或玩家重连后自动恢复播放（时间线从第一步开始）。
* 播放头（当前在第几步、第几 tick）只在内存中，不写盘。

## 三、命令

前缀 `/headfx`，别名 `/hfx`。除 `admin` 外都必须由玩家本人执行。

### 片段管理

| 命令 | 说明 |
|---|---|
| `/hfx list` | 列出自己的片段、步数、总 tick，并显示配额占用 |
| `/hfx new <名称>` | 新建空片段（名称 1~16 位，字母/数字/`_`/`-`） |
| `/hfx show <片段>` | 查看每一步的参数 |
| `/hfx del <片段>` | 删除片段（若正在播放会停止） |
| `/hfx clear <片段>` | 清空步骤但保留片段 |

### 步骤编辑

| 命令 | 说明 |
|---|---|
| `/hfx add <片段> <粒子> <持续tick>` | 追加一步（其余参数取默认值） |
| `/hfx set <片段> <序号> <字段> <值>` | 字段：`count` `duration` `interval` `speed` `spread` `dx` `dy` `dz` `radius` `period` `phase` |
| `/hfx rm <片段> <序号>` | 删除某一步（序号从 1 开始） |

### 播放控制

| 命令 | 说明 |
|---|---|
| `/hfx play <片段>` | 循环播放 |
| `/hfx once <片段>` | 只播一轮后自动停止（预览用） |
| `/hfx stop` | 停止头顶特效 |

### 管理员（权限等级 ≥ 2）

| 命令 | 说明 |
|---|---|
| `/hfx admin info` | 档案数 / 片段数 / 播放中数量 + 当前配额 |
| `/hfx admin reload` | 重新读取 `config.json` |
| `/hfx admin stop <玩家>` | 强制停止某位玩家（支持离线玩家） |
| `/hfx admin quota <玩家> <上限>` | 单独设置某玩家的片段上限，`0` 表示恢复默认 |

### 命令与权限

所有命令注册在同一个权限节点 `headfx:command.use` 下（默认 `allow`）；
`admin` 子命令另外要求运行者权限等级 ≥ 2。

| 命令 | 权限 | 说明 |
|---|---|---|
| `/headfx`、`/hfx` | `headfx:command.use` | 头顶循环粒子特效主命令 |
| `/hfx help` | `headfx:command.use` | 显示命令总览 |
| `/hfx list` | `headfx:command.use` | 列出自己的片段、步数、循环时长与配额占用 |
| `/hfx new <名称>` | `headfx:command.use` | 新建空片段 |
| `/hfx del <片段>` | `headfx:command.use` | 删除片段 |
| `/hfx show <片段>` | `headfx:command.use` | 查看片段的每一步 |
| `/hfx clear <片段>` | `headfx:command.use` | 清空片段步骤但保留片段 |
| `/hfx add <片段> <粒子> <持续tick>` | `headfx:command.use` | 追加一步（20 tick = 1 秒） |
| `/hfx set <片段> <序号> <字段> <值>` | `headfx:command.use` | 修改某一步的数值字段 |
| `/hfx rm <片段> <序号>` | `headfx:command.use` | 删除某一步 |
| `/hfx play <片段>` | `headfx:command.use` | 循环播放片段 |
| `/hfx once <片段>` | `headfx:command.use` | 只播一轮（预览） |
| `/hfx stop` | `headfx:command.use` | 停止头顶特效 |
| `/hfx particles [页码]` | `headfx:command.use` | 列出可用粒子名 |
| `/hfx admin info` | `headfx:command.use` + 权限等级 2 | 查看档案/片段/播放中数量与当前配额 |
| `/hfx admin reload` | `headfx:command.use` + 权限等级 2 | 重新载入 `config.json` |
| `/hfx admin stop <玩家>` | `headfx:command.use` + 权限等级 2 | 强制停止某位玩家的特效 |
| `/hfx admin quota <玩家> <上限>` | `headfx:command.use` + 权限等级 2 | 设置单人片段上限，`0` 恢复默认 |

### 示例：头顶转圈光环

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

`period 24` 表示 1.2 秒转一圈；`interval 1` 每 tick 都发射，一圈采样 24 个点（每 15° 一个）。
想转得更快就调小 `period`，想把光环撑大就调大 `radius`。

### 示例：三步循环的「火焰 + 末地烛 + 心」

```bash
/hfx new hat
/hfx add hat flame 40
/hfx set hat 1 dy 0.2
/hfx set hat 1 count 4
/hfx add hat end_rod 40
/hfx set hat 2 dz 0.0
/hfx add hat heart 40
/hfx set hat 3 dy 0.5
/hfx set hat 3 interval 4
/hfx play hat
```

## 四、数量控制（三层配额 + 兜底预算）

`config.json`（首次加载自动生成）：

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

| 层 | 控制什么 | 谁受约束 |
|---|---|---|
| `max_clips` / `max_clips_op` | 每位玩家能建几个片段 | 普通玩家 / OP |
| `profile.quota` | 单人覆盖值 | `/hfx admin quota` 下发，优先于上面两项 |
| `max_steps` / `max_steps_op` | 单个片段多少步 | 普通玩家 / OP |
| `max_count_per_step` | 单步单次粒子数 | 所有人 |
| `max_particles_per_tick` | 全服每 tick 粒子总预算 | 所有人（超出则本 tick 剩余玩家不发射） |

配额的判定规则：

1. 若玩家有 `quota` 覆盖值 → 只受它约束；
2. 否则权限等级 ≥ 2 用 `*_op`，其余用默认值；
3. 超限时命令直接报错并提示当前占用，不会静默截断。

> 换算参考：一位玩家一步 `count 4`、`interval 2` 时，稳态约占 2 粒子/tick；
> 50 位玩家同时播放约 100 粒子/tick，远低于默认 256 的预算。

## 五、构建与部署

前置：提供 `wasm32-wasip3` 目标的 Rust 工具链（Rust 1.100+）。

```bash
rustup target add wasm32-wasip3
cd headfx
cargo build --release            # .cargo/config.toml 已指定 wasm32-wasip3
```

产物：`target/wasm32-wasip3/release/headfx.wasm`（约 660 KB）。

部署：

```bash
cp target/wasm32-wasip3/release/headfx.wasm <服务端>/plugins/headfx.wasm
```

`pumpkin.toml` 里只给这个插件放行文件权限：

```toml
[plugins.overrides.headfx]
allowed_permissions = ["fs.read.data", "fs.write.data"]
max_memory_mb = 64
```

插件不需要网络权限，也不读取环境变量。

## 六、目录结构

```
headfx/
├── .cargo/config.toml     # target = wasm32-wasip3
├── Cargo.toml
└── src/
    ├── lib.rs             # 插件入口、每 tick 主循环、加入/离开事件
    ├── command.rs         # /hfx 命令树、参数解析、补全
    ├── store.rs           # 全局状态、持久化、配额校验、时间线推进
    ├── model.rs           # Clip / Step / Profile / Playhead
    ├── lang.rs            # 双语文案（En / Zh）与错误翻译
    ├── config.rs          # config.json
    └── particles.rs       # 粒子名 → Particle 枚举（约 128 种）
```

## 七、已知限制

1. **没有跟随实体**：粒子是逐 tick 在玩家坐标处生成的，玩家高速移动（鞘翅、传送）时会
   有 1 tick 的位置滞后；不影响观感，但不是「绑定」在实体上的。
2. **`block` / `item` 粒子不可用**：WIT 只暴露枚举，缺少方块/物品数据，命令会直接拒绝。
3. **颜色无法自定义**：`dust`、`dust_color_transition` 等只能用客户端默认颜色。
4. **预算耗尽会掉帧而非排队**：`max_particles_per_tick` 用尽后，本 tick 剩余玩家不发射，
   其时间线也不推进（下一 tick 继续），高负载下会出现轻微不同步。
5. **重启后从头播放**：`active` 片段名持久化，但播放进度不持久化。
6. **修改正在播放的片段会重置进度**：`add` / `rm` / `clear` 后时间线回到第一步。
7. **只有两种语言**：英文与简体中文；`zh_tw` / `zh_hk` 回落到简体中文，其他语言回落英文。
8. **环绕只在水平面内**：角度绕 Y 轴旋转，暂不支持倾斜的光环平面。

## 八、后续可扩展方向

* 用 `TextDisplay` / `BlockDisplay` 实体做「附着」特效（API 已有 `display` 模块）；
* 片段导出/导入（`/hfx export` 输出 JSON 文本，方便分享）；
* 播放速度倍率、随机步骤、条件播放（潜行/疾跑时才显示）；
* 与权限插件联动，把 `max_clips` 做成权限节点而非全局配置。
