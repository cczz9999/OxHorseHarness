# 牛马搭子 OxHorseHarness

> 看清每一秒的价值。

[![CI](../../actions/workflows/ci.yml/badge.svg)](../../actions/workflows/ci.yml)
[![Release](../../actions/workflows/release.yml/badge.svg)](../../actions/workflows/release.yml)
[![Latest Release](../../releases/latest.svg)](../../releases/latest)

**牛马搭子（OxHorseHarness）** 是一款 Windows 桌面实时工资挂件：金额按秒滚动，摸鱼、午休、加班一目了然。
纯本地运行，无账号、无遥测，默认不联网。

**English:** A lightweight, privacy-first real-time salary widget for Windows. Built with Tauri 2 + Vue 3.
Everything stays on your machine — no account, no telemetry, no network by default.
The UI speaks English and Simplified Chinese (Settings → System → Language).

| | |
|---|---|
| ![悬浮卡片](docs/screenshots/float-card.jpg) | ![加班状态](docs/screenshots/float-card-overtime.jpg) |
| ![桌面小猫](docs/screenshots/float-card-cat.jpg) | ![右键菜单](docs/screenshots/float-menu.jpg) |

![统计](docs/screenshots/panel-stats.jpg)

## 下载与安装

前往 [Releases](../../releases/latest) 下载：

| 版本 | 文件 | 说明 |
|---|---|---|
| 安装版 | `OxHorseHarness_x.y.z_x64-setup.exe` | 双击安装，**不需要管理员权限** |
| 便携版 | `OxHorseHarness-x.y.z-win-x64-portable.zip` | 解压即用，数据保存在 exe 旁边的 `data` 目录 |
| 校验 | `SHA256SUMS.txt` | 每个文件的 SHA-256 |

系统要求：Windows 10 / 11（64 位），系统自带 WebView2 运行时（Windows 11 默认已安装）。

安装后，托盘图标可能被 Windows 收进了任务栏右下角的"隐藏的图标"里，点 `^` 展开即可看到，
可以把它拖到任务栏上常驻。

## 功能

### 计薪引擎

- **三种口径互相折算**：月薪、日薪、时薪填一种即可，另外两种自动算出
- **计薪天数**：按当月排班天数，或固定天数（默认 21.75）
- **作息**：上下班时间、每日不同作息、午休不计薪（可选"午休也计薪"）
- **排班**：每周工作日任意勾选；双休 / 单休 / 大小周 / 自定义月休
- **节假日与调休**：在日历中按年导入中国大陆的放假和补班安排，只添加未来尚未标记的日期
- **跨零点夜班**：下班时间不晚于上班时间时自动按夜班计算，金额归到下班那天，跨零点数字不归零
- **加班**：倍率可配（1.5× / 2× / 自定义），可设时长上限
- **全天候模式**：月薪摊到整月每一秒，睡觉也在涨
- **按时间重算，绝不逐秒累加**：电脑休眠再唤醒、随时改配置，都不会有累计误差

### 悬浮窗

- **三种形态**：悬浮卡片、迷你条（双击切换）、Flex 全屏看板
- 永远置顶、不抢焦点，拖到屏幕边缘自动吸附，每种形态分别记住位置
- 三层独立透明度（背景 / 信息卡 / 整体）、鼠标穿透、多显示器与缩放自适应
- 数字逐位平滑滚动，进位闪绿，金额回退变红；加班时整张卡片转红
- 显示内容逐项开关：日期、时间、农历、速率、倒计时、工时进度、本月 / 本期累计、发薪日、语录、等价换算、心愿单、桌面小猫
- **省电**：主面板收进托盘、悬浮窗被隐藏后，页面里的动画和定时刷新都会停；视频背景只在用得上的时候播放——
  悬浮窗被隐藏、或者休息日 / 请假 / 下班后金额不再变化时自动停住（可以在设置里关掉）

![Flex 全屏](docs/screenshots/flex.jpg)

### 发薪日与提醒

- 发薪日倒计时；发薪日撞周末时自动提前到最近的工作日；本期累计
- 上班提醒、下班前 N 分钟、下班提醒、收入里程碑、加班警告、休息日提醒、发薪日提醒，每条都能单独开关
- 免打扰时段
- **健康提醒**：久坐、护眼（20-20-20）、喝水，间隔各自可调。按"你在电脑前连续待了多久"计时，
  中途走开超过 5 分钟就重新算；默认关闭
- 下班、发薪日、里程碑达成时的全屏金币雨

### 情绪价值

- **心愿单**：看着"今天已经赚到 0.3 台 Switch"，带进度条和预计达成日
- **等价换算**：今天的工作相当于几杯咖啡、几顿火锅，物品和单价都能改
- **裸辞倒计时**：填上目标存款、已经攒了多少、每月能存，看看离"随时可以走"还有几个月
- **语录**：毒鸡汤和鼓励的话定时轮换，可以自己添加
- **抽一签**：下午犯困的时候用
- **今日战绩卡**：一键生成图片，保存或分享

### 摸鱼统计

记录前台应用的使用时长，把收入拆成 **搬砖收入 / 摸鱼收入 / 加班收入** 三条线；
应用排行、每日摸鱼日报、一键切换"现在在搬砖 / 在摸鱼"、CSV 导出，
还有一句"带薪摸鱼 1 小时 10 分，白拿 ¥65，够买 3 杯奶茶"。
**默认关闭**，且只记录进程名和时长——不截屏、不读取窗口标题和内容、不上传。

![摸鱼统计](docs/screenshots/panel-monitor.jpg)

### 统计

每日收入自动落库，周 / 月汇总（累计收入、平均日薪、满勤天数），月度热力图，近 31 天走势，
零点后第一次打开时的"昨日账单"，CSV 导出。
**周报 / 月报**：一个星期、一个月份过完后的第一次打开会自动弹出，和上一期比一比；
统计页上也能随时查看本周、本月的战报。刚装上（或者从旧版本升级上来）的那一次不会补弹，从下一期开始。

### 隐私

- **本地优先**：所有数据只保存在这台电脑上
- **防窥模式**：一键把金额变成 `****`、Emoji 或高斯模糊（全局热键切换）
- **加密备份**：用密码加密导出全部配置与历史，换电脑时导入即可；密码不会被保存
- **不出现在截图里**：截图、录屏、屏幕共享中都看不到悬浮窗
- **脱敏日志**：诊断日志里的工资和用户目录会自动打码
- 更新检查和网络校时可以关闭，节假日只在手动导入时联网

### 个性化

深色 / 浅色 / 跟随系统，三套配色（默认 / 赛博朋克 / 暗金），图片 / 视频 / 动态渐变背景，
界面缩放 50%–150%，农历显示。

界面语言有**简体中文**和**English**两种，也可以跟随 Windows 的显示语言（设置 → 系统与备份 → 界面语言）：
窗口、提醒气泡、托盘菜单、内置语录和签文都会跟着切换，新安装时的默认等价换算物品也按语言给。

| | |
|---|---|
| ![English UI](docs/screenshots/float-en.jpg) | ![English menu](docs/screenshots/float-menu-en.jpg) |

| 页面 | |
|---|---|
| ![日历](docs/screenshots/panel-calendar.jpg) | ![心愿单](docs/screenshots/panel-wishes.jpg) |

## 快捷键

默认值都可以在"设置 → 隐私与热键"里修改。

| 热键 | 作用 |
|---|---|
| `Ctrl + Alt + M` | 显示 / 隐藏悬浮窗 |
| `Ctrl + Alt + H` | 切换防窥模式 |
| `Ctrl + Alt + T` | 切换鼠标穿透 |
| 双击悬浮窗 | 悬浮卡片 ↔ 迷你条 |
| 右键悬浮窗 | 菜单 |
| `Esc`（Flex 全屏时） | 收起 Flex |

开启鼠标穿透后悬浮窗自身点不到，用 `Ctrl + Alt + T` 或托盘菜单关回来。

## 数据保存在哪里

| | 安装版 / 普通运行 | 便携版 |
|---|---|---|
| 配置、背景素材 | `%APPDATA%\com.oxhorse.harness\` | exe 旁边的 `data\` |
| 统计数据库 | `%LOCALAPPDATA%\com.oxhorse.harness\` | exe 旁边的 `data\` |
| 日志 | `%LOCALAPPDATA%\com.oxhorse.harness\logs\` | exe 旁边的 `data\logs\` |

把任意一份 `OxHorseHarness.exe` 放进某个文件夹，并在旁边新建一个名为 `portable.txt` 的空文件，
它就以便携模式运行。

## 暂未包含

以下功能在规划中，当前版本还没有：

- 社保、公积金与个税（税后到手口径）
- 真实工资入账（工资条 / 账单导入）
- 繁体中文界面
- 提示音（提醒目前只有气泡，没有声音）

## 从源码构建

需要 [Node.js](https://nodejs.org) ≥ 22.12、[pnpm](https://pnpm.io) ≥ 11、[Rust](https://rustup.rs)
和 [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-studio-build-tools/)（勾选"使用 C++ 的桌面开发"）。

```powershell
pnpm install
pnpm tauri dev      # 开发调试
pnpm tauri build    # 构建正式版，产物在 src-tauri/target/release/bundle/nsis/
```

提交前请确保单元测试全部通过（与 CI 一致）：

```powershell
pnpm typecheck
pnpm test
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

### 端到端回归

单元测试之外还有一套端到端回归：把构建好的程序复制到临时的便携目录里启动（数据与日常使用的完全隔离），
通过调试协议操作真实的窗口和后端命令，逐项检查计薪、悬浮窗、数据、摸鱼统计和系统集成。

```powershell
pnpm tauri build
pnpm e2e          # 运行前请先退出已经在运行的牛马搭子
```

### 在浏览器里调界面

不开桌面壳也能预览各个窗口（数据是写死的假数据）：

```powershell
pnpm dev
```

打开 `http://localhost:1420/?win=panel`。`win` 可以是 `float`（悬浮窗）、`menu`、`flex`、`toast`、`celebrate`；
悬浮窗还能用 `state=working|lunch|overtime|off|rest|leave|before|allday`、`form=mini`、`hide=mask|emoji|blur` 切换状态。

改布局时加上 `&stress=1`：数据换成极端值（最长的名称、最大的金额、6 位小数），并开启溢出自检——
内容伸出盒子、被裁掉的地方会画上红框，明细打印在控制台，也放在 `window.__oxhorseOverflow` 里；
`window.__oxhorseWhy(元素)` 能查出是哪个下级把一块区域撑宽的。只想开自检、不改数据，用 `&audit=1`。

README 里的截图也是用假数据生成的。改了界面之后跑一遍，会自己起开发服务器、
用无头 Edge 按 2 倍像素重拍 `docs/screenshots/` 下的全部截图（需要本机装有 Microsoft Edge）：

```powershell
pnpm shots
```

### 目录结构

```
src/                    前端（Vue 3 + TypeScript）
  api/                  与 Rust 通信的封装；在浏览器里预览界面时自动切换为假数据
  lib/                  排班规则（与 Rust 引擎一致的前端镜像）、统计、CSV、分享卡等纯函数
  float/                悬浮窗：卡片、迷你条、右键菜单、背景、桌面小猫
  panel/                主面板：设置、统计、日历、心愿单、摸鱼统计
  flex/ overlay/        Flex 全屏看板、气泡通知、庆祝动画
  i18n/                 界面文案（目前只有简体中文，预留了多语言入口）
src-tauri/              后端（Rust）
  src/engine/           计薪引擎：所有数字都是 (配置, 当前时刻) 的纯函数
  src/ticker.rs         心跳线程：每秒重算，驱动提醒、落库、采样、界面推送
  src/windows.rs        窗口管理
  src/monitor.rs        摸鱼统计（前台应用采样）
scripts/                工具脚本（生成图标和 README 截图、统一版本号、调试、端到端回归）
.github/workflows/      CI 与发版流程
```

### 调试正在运行的应用

带着远程调试端口启动，然后用自带的小脚本查看各个窗口：

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9222"
.\OxHorseHarness.exe
node scripts/cdp.mjs list                      # 列出窗口
node scripts/cdp.mjs shot float shot.png       # 给悬浮窗截图
```

## 参与贡献

欢迎提 Issue 和 Pull Request。发版流程：修改版本号（`pnpm version:bump 0.2.0`），
合并后推送 `v0.2.0` 标签，GitHub Actions 会自动构建并发布 Release。

## 许可证

本项目采用 [MIT 许可证](LICENSE)：可以自由使用、修改、分发和商用，请保留版权与许可声明。

项目里用到的第三方库各有自己的许可证，其中图标来自 Lucide（ISC），详见文末致谢。

## 致谢

- [Tauri](https://tauri.app)、[Vue](https://vuejs.org)、[Pinia](https://pinia.vuejs.org)
- 图标来自 [Lucide](https://lucide.dev)（ISC 许可证）
- 农历数据来自 [lunar-typescript](https://6tail.cn/calendar-api.html)（MIT 许可证）
- 产品思路参考了 GitHub 上众多开源的实时工资挂件项目

![设置](docs/screenshots/panel-settings.jpg)
