# MyPad

轻量 Windows 文本 / Markdown 草稿本。

- **关闭不用保存**：新建即写，停止输入约 0.8 秒后自动写盘；关闭标签、退出程序都不弹“是否保存”，重开后原样恢复（光标、标签顺序都保留）。
- **兼容 Markdown**：源码高亮（标题、粗斜体、代码、链接、图片、列表、引用）；按 F12 在浏览器中预览，编辑后约 1 秒自动刷新。
- **直接贴图**：截图后 Ctrl+V，图片自动存为 PNG，并插入 `![](...)`；也可以把图片文件拖进窗口。
- 常用编辑功能：多标签、查找替换（普通 / 转义 / 正则 / 全词 / 选区）、UTF-8 / UTF-8 BOM / UTF-16 / GBK、CRLF / LF、行操作、自动换行、行号、缩放。

不做：插件、宏、运行命令、终端、账号、同步。

## 使用

把 `mypad.exe` 和 `Scintilla.dll` 放在同一目录，直接运行即可。

| 操作 | 快捷键 |
|---|---|
| 新建草稿 / 关闭标签 / 恢复关闭的标签 | Ctrl+N / Ctrl+W / Ctrl+Shift+T |
| 保存为文件 / 另存为 | Ctrl+S / Ctrl+Shift+S |
| 粘贴（剪贴板只有图片时自动存图）/ 强制按图片粘贴 | Ctrl+V / Ctrl+Shift+V |
| 查找 / 替换 / 下一个 / 上一个 | Ctrl+F / Ctrl+H / F3 / Shift+F3 |
| Markdown 模式 / 浏览器预览 | Ctrl+Shift+M / F12 |
| 复制行 / 删除行 / 移动行 / 跳转行 | Ctrl+D / Ctrl+Shift+K / Alt+↑↓ / Ctrl+G |
| 切换标签 | Ctrl+Tab / Ctrl+Shift+Tab，或鼠标中键关闭、双击空白处新建 |

### 数据放在哪里

```
%APPDATA%\MyPad\
  session.json                 标签、光标、设置
  drafts\<id>\content.md       草稿正文（普通 UTF-8 文本，任何编辑器都能打开）
  drafts\<id>\assets\*.png     草稿里粘贴的图片
  backup\<id>.txt              已打开文件的未保存修改（原文件在 Ctrl+S 前不改动）
  trash\<id>\                  删除的草稿，保留 30 天
```

- 关闭的草稿可以从“文件 → 草稿”找回，删除的草稿可以从“文件 → 回收站”恢复。
- 草稿另存为 `D:\notes\a.md` 时，用到的图片会复制到 `D:\notes\a.assets\`，链接自动改写。
- 在已有文件里粘贴图片，图片直接存到 `<文件名>.assets\`。
- 程序崩溃时，最多丢失最后约 1 秒的输入。

## 开发

只需要 Rust（本机使用 `stable-x86_64-pc-windows-gnu`），不需要 C/C++ 编译器和 Windows SDK。

```powershell
cargo build --release                                         # target\release\mypad.exe（Scintilla.dll 自动复制）
cargo test                                                    # 单元测试
cargo test --test e2e -- --ignored --test-threads=1           # 端到端：真实启动程序（最小化、不抢焦点），会改写剪贴板
powershell -ExecutionPolicy Bypass -File scripts\measure.ps1  # 启动时间与内存
powershell -ExecutionPolicy Bypass -File scripts\package.ps1  # 便携包 dist\MyPad-<版本>-x64.zip
```

| 模块 | 职责 |
|---|---|
| `src/main.rs` | 入口、单实例转发、消息循环 |
| `src/app.rs` | 文档模型、标签生命周期、自动保存、会话恢复、外部修改检测 |
| `src/ui.rs` | 窗口过程、布局、自绘标签栏与状态栏、DPI |
| `src/commands.rs` | 菜单、快捷键、保存 / 另存为、粘贴图片、查找替换 |
| `src/store.rs` | 数据目录、会话 JSON、后台写盘线程 |
| `src/textio.rs` | 编码检测与转换、换行、原子写入 |
| `src/search.rs` | 基于 `regex` 的查找替换（线性时间，不会卡死） |
| `src/mdstyle.rs` | Markdown 行级高亮（Scintilla 容器词法器） |
| `src/images.rs` | DIB→PNG、图片命名、链接生成与迁移 |
| `src/preview.rs` | Markdown → HTML 浏览器预览 |
| `src/findbar.rs`, `src/dialogs.rs`, `src/clipboard.rs`, `src/sci.rs`, `src/win.rs` | 控件与 Win32 封装 |

设计说明见 [docs/MyPad-redesign-v2.md](docs/MyPad-redesign-v2.md)。旧的 Tauri 版和 C++ 原生候选版归档在 `legacy/`。
