# CodexBar

CodexBar 是一个面向 Windows 开发者的 AI 用量监控工具。它常驻系统托盘，并提供桌面悬浮监控窗，用来快速查看 OpenAI Codex 与 Antigravity 等 AI 编程工具的剩余额度、重置时间和当前状态。

这个项目的目标很简单：让开发者在写代码时不用反复打开网页、CLI 或设置页面，就能知道自己的 AI 编程配额还剩多少。

## 功能特色

- Windows 系统托盘常驻，点击托盘图标即可打开用量面板。
- 支持类 TrafficMonitor 的桌面悬浮窗，可显示实时进度条。
- 悬浮窗支持拖动、锁定和位置持久化，重启后可恢复上次位置。
- 支持后台定时刷新和手动刷新。
- 支持本地配置持久化，包括 Provider 启停、刷新间隔、请求头和悬浮窗设置。
- 用量变化会同步更新托盘图标、主面板和悬浮窗。
- 前端显示剩余额度，托盘图标保留占用比例聚合，便于快速判断风险。

## 当前支持的 Provider

### OpenAI Codex

- 自动读取本机 `~/.codex/auth.json`。
- 支持通过 `CODEX_HOME` 指定 Codex 配置目录。
- 请求 `https://chatgpt.com/backend-api/wham/usage` 获取用量信息。
- 解析 `5h` 与 `周` 两个窗口，并分别展示剩余百分比与重置时间。
- 当本机凭证包含 `account_id` 时，会自动补充 `ChatGPT-Account-Id` 请求头。

### Antigravity

- 自动探测 Windows 本地 `language_server_windows_x64.exe` 进程。
- 自动读取本地语言服务的 `csrf_token` 与端口。
- 调用 Antigravity 本地语言服务接口读取模型配额。
- 默认无需手动填写 token 或 headers。

## 技术栈

### 桌面端

- Tauri 2
- Rust
- Tokio
- reqwest
- serde

### 前端

- React 19
- TypeScript
- Zustand
- Tailwind CSS
- Framer Motion
- lucide-react

## 项目结构

```text
src/
  components/              # React UI 组件
  lib/                     # Tauri command/event 封装
  stores/                  # Zustand 状态管理
  types.ts                 # 前端类型定义

src-tauri/
  src/
    config.rs              # 本地配置读写
    lib.rs                 # Tauri 入口、命令注册、刷新调度
    providers/             # Provider 抽象与具体实现
    tray_icon.rs           # 托盘图标绘制与交互
    widget.rs              # 悬浮窗创建与位置恢复
```

## 本地运行

安装依赖：

```bash
npm install
```

启动开发版：

```bash
npx tauri dev
```

前端构建：

```bash
npm run build
```

Rust 检查与测试：

```bash
cd src-tauri
cargo check
cargo test
```

打包 Windows 安装包：

```bash
npx tauri build
```

## 配置说明

CodexBar 的本地配置默认保存到：

```text
%APPDATA%\codexbar\config.json
```

OpenAI Codex 凭证默认读取：

```text
%USERPROFILE%\.codex\auth.json
```

如果希望使用默认本机凭证，设置页中的 Codex headers 保持 `{}` 即可。只有在需要手动覆盖时，才需要填写类似下面的内容：

```json
{
  "authorization": "Bearer your_access_token",
  "chatgpt-account-id": "your_account_id"
}
```

Antigravity 推荐保持 headers 为空或 `{}`，由程序自动探测本地语言服务。

## 隐私与安全

- CodexBar 只在本机读取配置和凭证，用于请求对应 Provider 的用量接口。
- 项目不会把本机 token 写入仓库，也不会上传本地配置文件。
- 请不要提交 `%APPDATA%\codexbar\config.json`、`~/.codex/auth.json` 或任何真实请求头。

## 当前状态

项目目前处于可用原型阶段，核心链路已经打通：

- Codex 双窗口剩余额度展示。
- Antigravity 本地语言服务额度读取。
- 托盘、主面板和悬浮窗状态同步。
- 本地配置与悬浮窗位置持久化。
- 前端构建、Rust 编译检查和关键逻辑测试。

后续计划包括更完善的错误诊断、更多 Provider 支持、安装说明优化和更完整的测试覆盖。

## 致谢

本项目参考和借鉴了以下项目的思路：

- [steipete/CodexBar](https://github.com/steipete/CodexBar)
- [Finesssee/Win-CodexBar](https://github.com/Finesssee/Win-CodexBar)
