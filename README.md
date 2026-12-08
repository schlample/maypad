# MyPad

轻量 Windows 文本 / Typora 式实时预览 Markdown 草稿本。

- **关闭不用保存**：新建即写，停止输入约 0.8 秒或切换窗口失焦时自动写盘；关闭标签、退出程序都不弹“是否保存”，重开后原样恢复（光标、标签顺序都保留）。
- **Typora 式单栏实时预览**：Markdown 模式默认直接显示排版效果（隐藏非当前编辑行的 `#`、`**`、`*`、`~~`、`` ` ``、`[](url)`、`---`、`````` `````` 等语法标记，渲染标题分割线、粗斜体、删除线、代码底色、可点击任务复选框 `☐`/`☑`、引用竖线与代码块语言角标）；光标移入某行时自动展开该行标记便于编辑，按 `Ctrl+/` 可随时一键切换纯源码视图，按 `F12` 可在外部浏览器打开完整 HTML 预览。落盘始终是标准通用 UTF-8 Markdown 纯文本。
- **截图黏贴直接显示图片**：截图或复制图片后按 `Ctrl+V`（或右键粘贴、拖入图片文件），自动存为本地 PNG 并**直接在编辑器内联渲染为清晰位图**（不显示原始 `![](...)` 链接文本）；支持单击选中查看尺寸、双击调用系统看图打开、`Backspace`/`Delete` 整图原子删除（`Ctrl+Z` 一键撤销恢复）。
- **常见配置文件高亮与 JSON 工具**：自动识别并高亮 JSON/JSONC、YAML、TOML、INI（`.env`/`.conf`/`hosts` 等）、XML/HTML、Shell 与日志（Markdown 代码块同步复用），支持括号匹配、缩进参考线与 JSON 格式化/压缩/语法校验。
- **选中文字多色高亮与同词即时高亮**：支持 5 种预设色与系统调色板自定义颜色高亮选区或全文相同项（不改动原文内容、重启后自动恢复），选中文字时自动即时高亮文档中其余相同词。
- **常用编辑功能**：多标签（含 `+` 新建按钮、溢出滚动与右键菜单）、查找替换（普通 / 转义 / 正则 / 全词 / 选区，支持单步与整批撤销）、UTF-8 / UTF-8 BOM / UTF-16 LE / UTF-16 BE / GBK、CRLF / LF、行操作、自动换行、行号、缩放。

不做：插件、宏、运行命令、终端、账号、同步。

## 使用

把 `mypad.exe` 和 `Scintilla.dll` 放在同一目录，直接运行即可。

| 操作 | 快捷键 / 交互 |
|---|---|
| 新建草稿 / 关闭标签 / 恢复关闭的标签 | `Ctrl+N`（或点击标签栏 `+`）/ `Ctrl+W` / `Ctrl+Shift+T` |
| 保存为文件 / 另存为 | `Ctrl+S` / `Ctrl+Shift+S` |
| 粘贴（截图或图片文件直接内联渲染）/ 强制粘贴为图片 | `Ctrl+V` / `Ctrl+Shift+V`（或编辑器右键菜单） |
| 切换 Typora 实时预览 / Markdown 源码 | `Ctrl+/` |
| 切换 Markdown / 纯文本模式；外部浏览器预览 | `Ctrl+Shift+M` / `F12` |
| 任务复选框切换 / 打开超链接 / 打开内联图片 | 鼠标单击 `☐`/`☑` / `Ctrl+单击` 链接 / 双击图片 |
| 查找 / 替换 / 下一个 / 上一个 | `Ctrl+F` / `Ctrl+H` / `F3` / `Shift+F3` |
| 复制行 / 删除行 / 移动行 / 跳转行 | `Ctrl+D` / `Ctrl+Shift+K` / `Alt+↑↓` / `Ctrl+G` |
| 格式化 JSON | `Ctrl+Shift+J`（更多见“编辑 → JSON 工具”） |
| 多色高亮选中文字 / 清除选中 / 清除全部 | `Alt+1`~`Alt+5` / `Alt+0` / `Ctrl+Alt+0`（右键菜单支持自定义颜色与全文高亮） |
| 切换标签 | `Ctrl+Tab` / `Ctrl+Shift+Tab`，或鼠标中键关闭、右键标签菜单 |

### 数据放在哪里

```text
%APPDATA%\MyPad\
  session.json                 标签、光标、实时预览开关与窗口设置
  drafts\<id>\content.md       草稿正文（普通 UTF-8 Markdown 文本，任何编辑器都能打开）
  drafts\<id>\assets\*.png     草稿里粘贴的图片
  backup\<id>.txt              已打开文件的未保存修改（原文件在 Ctrl+S 前不改动）
  trash\<id>\                  删除或已另存为正式文件的旧草稿，保留 30 天
```

- 关闭的草稿可以从“文件 → 草稿”找回，删除的草稿可以从“文件 → 回收站”恢复。
- 草稿另存为 `D:\notes\a.md` 时，用到的图片（含带空格或括号的文件名）会自动复制到 `D:\notes\a.assets\`，链接自动安全改写。
- 在已有文件里粘贴图片，图片直接存到 `<文件名>.assets\` 并实时内联显示。
- 程序异常终止时，最多丢失最后约 0.8 秒尚未落盘的输入。

## 开发与基准指标

只需要 Rust（本机使用 `stable-x86_64-pc-windows-gnu`），不需要 C/C++ 编译器和 Windows SDK。

- **体积与性能实测（v0.4.0 Release）**：`mypad.exe` 2.03 MiB + `Scintilla.dll` 1.08 MiB（便携压缩包 1.48 MiB）；热启动至窗口就绪中位数 **209 ms**；空白私有提交内存 **4.8 MiB**；遍历打开 30 个 50 KiB 实时预览草稿私有提交内存仅 **7.8 MiB**。

```powershell
cargo build --release                                         # target\release\mypad.exe（Scintilla.dll 自动复制）
cargo test                                                    # 单元测试（46 项）
cargo test --test e2e -- --ignored --test-threads=1           # 端到端测试（9 项，真实启动进程并生成视觉截图）
powershell -ExecutionPolicy Bypass -File scripts\measure.ps1  # 启动时间与内存实测
powershell -ExecutionPolicy Bypass -File scripts\package.ps1  # 便携包 dist\MyPad-<版本>-x64.zip
```

| 模块 | 职责 |
|---|---|
| `src/main.rs` | 入口、同数据目录单实例精确转发、多屏位置校验、编辑器子类化绘制与交互 |
| `src/app.rs` | 文档模型、标签生命周期、自动保存、会话恢复、实时预览行级重排与外部修改检测 |
| `src/ui.rs` | 窗口过程、布局、自绘标签栏（含 `+` 与溢出滚动）与像素测量状态栏、右键菜单入口 |
| `src/commands.rs` | 菜单、中文右键菜单、快捷键、原子化保存 / 另存为、图片粘贴、查找替换 |
| `src/mdstyle.rs` | Typora 式动态语法隐藏与 Markdown 行级词法着色器 |
| `src/syntax.rs` | 常见配置文件/日志/脚本语法识别、按行词法着色与 JSON 格式化校验 |
| `src/mdview.rs` | Scintilla 行注解高度预留、内联图片缓存抗锯齿渲染、可点击复选框与引用/分割线叠加绘制 |
| `src/images.rs` | DIB→PNG、纯 Rust PNG 与 GDI+ 多格式解码缩放、平衡括号链接解析与资源迁移 |
| `src/store.rs` | 数据目录、会话 JSON、后台顺序写盘线程 |
| `src/textio.rs` | UTF-8 / UTF-16 LE & BE / GBK 编码检测转换、换行检测、原子替换写入 |
| `src/search.rs` | 基于 `regex` 的线性时间查找替换（保留完整上下文零宽断言边界） |
| `src/preview.rs` | Markdown → HTML 外部浏览器自动刷新预览与退出清理 |
| `src/findbar.rs`, `src/dialogs.rs`, `src/clipboard.rs`, `src/sci.rs`, `src/win.rs` | 原生控件、剪贴板与 Scintilla / Win32 封装 |

更新记录见 [CHANGELOG.md](CHANGELOG.md)，设计说明见 [docs/MyPad-redesign-v2.md](docs/MyPad-redesign-v2.md)。旧的 Tauri 版和 C++ 原生候选版归档在 `legacy/`。

## License

MyPad 的原创代码采用 [MIT License](LICENSE)。

第三方依赖、Scintilla 及其他随程序分发的组件仍适用各自的许可证；请在再分发时保留相应的版权与许可声明。
