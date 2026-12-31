# Pot GPUI

基于 **Rust + GPUI** 构建的超轻量、GPU 原生桌面划词翻译与 OCR 工具。不依赖 WebView、Electron 或 Tauri，单文件绿色运行，兼具原生性能与低饱和现代桌面交互体验。

---

## 核心特性

- **原生 GPU 渲染与 Pebrel 风格界面**：无边框一体化标题栏，内置 **12 套低饱和精选主题**（Nord / Nord Light / Warm Sand / Catppuccin Mocha & Latte / Breeze Dark & Light / Mint Dark & Light / Silver Light / Slate Light / Glass Dark），支持跟随系统深浅色自动配对与标准/紧凑两种界面密度。
- **多引擎并行翻译与流式输出**：
  - **内置翻译**：必应翻译（免费）、谷歌翻译（免费）、DeepL / DeepLX。
  - **AI 大模型与本地推理**：原生支持 Google Gemini、Ollama 本地模型，以及 OpenAI 兼容协议一键预设（DeepSeek、OpenAI、硅基流动、OpenRouter、智谱 BigModel、通义千问、Kimi、豆包方舟、Groq 与自定义兼容端点），支持流式输出与多种翻译提示词风格。
- **原生 Markdown 译文呈现**：翻译窗口支持 GPU 原生 Markdown 渲染与纯文本一键切换，每张译文卡片支持耗时显示、单引擎重试、复制状态反馈与系统 TTS 语音朗读。
- **截图 OCR 识别翻译**：内置框选区域截图与 Windows 原生 WinRT OCR 引擎，离线快速识别并翻译屏幕文字。
- **交互式快捷键录制与热更新**：在设置页直接按键录制全局热键，保存后即时生效，无需重启应用。
- **高效设置与数据管理**：
  - 设置页侧边栏支持中文/拼音/英文关键词模糊搜索；
  - 每个配置项支持单行恢复默认，全局「恢复默认设置」自动保留已配置的翻译服务 API Key 与 WebDAV 凭据；
  - 本地 SQLite 翻译历史实时检索，支持本地 JSON 导入导出及 WebDAV（坚果云 / Nextcloud / Alist 等）云端备份恢复。
- **外部扩展生态兼容**：内置本地 HTTP 服务（默认 `127.0.0.1:60828`），兼容 **SnipDo**、**PopClip**、**Quicker** 与自定义脚本，并提供专属 SnipDo 扩展包 `pot-gpui.pbar`。

---

## 快速开始

### 1. 直接下载使用（Windows）

前往 [GitHub Releases](https://github.com/linjiangxian0/pot-gpui/releases) 下载最新版本：

- `pot-gpui.exe`：Windows x64 单文件绿色版，下载后双击即可运行，最小化常驻系统托盘。
- `pot-gpui.pbar`：可选的 SnipDo 划词翻译扩展包。

配置文件默认保存在 `%APPDATA%\pot-gpui\config.json`。

### 2. 配置 SnipDo 划词扩展

`pot-gpui` 内置了仿照原版 Pot Translation 设计的专属 SnipDo 扩展，选中任意屏幕文字即可在 SnipDo 浮动栏一键调用翻译：

- **方式一（应用内安装）**：打开 Pot GPUI「偏好设置 → 常规与外观 → 外部扩展与接口」，点击 **一键安装** 或 **导出 `.pbar`**。
- **方式二（手动安装）**：从 Releases 或本仓库 [`plugins/snipdo/pot-gpui.pbar`](plugins/snipdo/pot-gpui.pbar) 获取扩展包并双击导入 SnipDo。

> 插件脚本会自动读取 `%APPDATA%\pot-gpui\config.json` 中的 `server_port`（读取失败时回退至默认端口 `60828`），修改端口后无需重新打包插件。

---

## 快捷键

### 全局快捷键（可在设置页自定义并即时生效）

| 功能 | 默认快捷键 |
| :--- | :--- |
| 划词翻译 | `Alt + D` |
| 输入翻译 | `Alt + A` |
| 截图 OCR 翻译 | `Alt + S` |

### 翻译窗口快捷键

| 功能 | 快捷键 |
| :--- | :--- |
| 复制第 1–9 张译文卡片 | `Ctrl + 1` ~ `Ctrl + 9` |
| 交换源语言与目标语言 | `Ctrl + Shift + S` |
| 关闭未置顶的翻译窗口 | `Esc` |

---

## 本地 HTTP 接口

应用启动时默认监听 `http://127.0.0.1:60828`（可在设置页修改），供 SnipDo、PopClip、Quicker 或自定义脚本调用：

| 路径 | 方法 | 说明 |
| :--- | :--- | :--- |
| `/` 或 `/translate` | `POST` | 请求体为 UTF-8 纯文本，弹出翻译窗口并翻译该文本；空正文则打开输入翻译 |
| `/selection_translate` | `GET` / `POST` | 触发划词翻译 |
| `/input_translate` | `GET` / `POST` | 打开输入翻译窗口 |
| `/ocr_translate` | `GET` / `POST` | 触发截图 OCR 并翻译 |
| `/ocr_recognize` | `GET` / `POST` | 触发截图 OCR 仅识别文字 |
| `/config` | `GET` / `POST` | 打开偏好设置窗口 |

PowerShell 调用示例：

```powershell
$body = [System.Text.Encoding]::UTF8.GetBytes("Hello, Pot GPUI!")
Invoke-WebRequest -Uri "http://127.0.0.1:60828/translate" -Method POST -Body $body -ContentType "text/plain; charset=utf-8" -UseBasicParsing
```

---

## 从源码构建

### 环境要求

- Rust 工具链（Edition 2021，Windows 需安装 MSVC Build Tools）

### 常用命令

```bash
# 快速类型与语法检查
cargo check

# 日常 Release 构建（已启用 16 并行代码生成单元与增量编译，二次构建极快）
cargo build --release

# 发行版极限优化构建（启用 Thin LTO 与单代码生成单元，体积更小）
cargo build --profile dist
```

构建产物位于 `target/release/pot-gpui.exe`（或 `target/dist/pot-gpui.exe`）。

### 重新打包 SnipDo 插件

修改 [`plugins/snipdo/`](plugins/snipdo/) 下的清单、脚本或图标后，运行以下脚本重新生成 `pot-gpui.pbar`（编译 `pot-gpui` 时会自动将该文件内嵌到二进制中）：

```powershell
powershell -ExecutionPolicy Bypass -File plugins/snipdo/pack.ps1
```

---

## 项目结构

```text
pot-gpui/
├── Cargo.toml
├── plugins/
│   └── snipdo/                # SnipDo 划词扩展源码、图标、打包脚本与 pot-gpui.pbar
└── src/
    ├── main.rs                # 应用入口、窗口管理与事件调度
    ├── event.rs               # 全局异步事件总线
    ├── config/                # 配置持久化、主题/密度枚举、AI 厂商预设
    ├── services/              # 翻译引擎（必应/谷歌/DeepL/Gemini/Ollama/OpenAI 兼容）
    ├── storage/               # SQLite 翻译历史与本地/WebDAV 备份同步
    ├── system/                # 全局热键热重载、HTTP 服务、WinRT OCR、TTS、系统托盘
    └── ui/                    # 主题系统、自定义动画控件、翻译窗口与偏好设置窗口
```

---

## 开源协议

本项目基于 [GPL-3.0](https://www.gnu.org/licenses/gpl-3.0.html) 协议开源。
