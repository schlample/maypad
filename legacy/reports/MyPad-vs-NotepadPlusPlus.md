# MyPad 与 Notepad++ 本机对比

## 2026-11-12 11:20 原生候选补充

上一次对比针对 Tauri 0.1.1，下方原始记录保留。用户已确认原生路线；现已生成原生 0.2.0 候选版。

| 场景 | NPP 8.8.5 历史本机样本 | 原生 MyPad 当前候选 |
| --- | ---: | ---: |
| 空白私有工作集 MiB | 16.184 | 5.156 |
| 30 份文本私有工作集 MiB | 21.602 | 11.473 |
| Markdown 私有工作集 MiB | 17.059，仅源码 | 14.059，30 草稿后源码加预览 |

原生候选私有提交为 19.543 / 29.547 / 33.820 MiB。NPP 数字是此前样本，没有重新启动 NPP；位数、数据集、逐标签访问和预览范围仍不完全等价，不能据此给出同负载性能倍数或宣布胜出。两次均使用 Windows PDH 私有工作集口径，并列出提交内存。

原生候选 20 次程序化就绪热启动 P95 为 750 ms，但仍缺物理输入/IME、视觉布局和重启冷启动验证；普通查找 359–422 ms 未满足 300 ms 预算。候选版没有整体验收通过，未发送通过邮件。详情见 [原生进展](MyPad-native-progress.md)。

2026-11-12，Windows 10 19045，Xeon E5-2680 v4，约32GiB RAM。

**结论：当前 MyPad 明显比本机 Notepad++ 更重，不能称为达到 Notepad++ 级别的轻量。** MyPad 的价值在独立可检索草稿库与内置 Markdown 流程；如果希望同时接近 Notepad++ 的纯文本资源占用，应优先验证原生编辑控件路线。

## 本机实测

内存口径为应用及所属子进程的 **私有工作集**，稳定10秒后取样；使用同一 Windows PDH 采样器，并核对全部目标 PID。单位 MiB。

| 场景 | 本机 Notepad++8.8.5 | MyPad0.1.1 候选 | 可比边界 |
| --- | ---: | ---: | --- |
| 单空白文档 | 16.184 | 88.141 | 同口径；前者x86，后者x64 |
| 30份约50KiB文本 | 21.602 | 161.387 | NPP启动传入30份文件；MyPad是新建并逐份访问的草稿；没有假设NPP已逐标签访问 |
| 约200KiB Markdown | 17.059，仅源码 | 518.543，混合工作流后源码+预览 | **不等价**：NPP没有预览插件；MyPad还保留此前30草稿、1MiB编辑/查找的会话 |
| 热启动可输入P95 | 未用相同终点测量 | 1925.845ms，20次 | 不给出不公平的启动速度倍数 |

MyPad同次测试：100次缓存切换P9517.5ms、1MiB脚本编辑到下一帧P9517ms、普通查找5次最大85.4ms。它们不包括真实键盘和中文输入法投递。

MyPad空白私有提交内存138.664MiB，30草稿222.824MiB，混合Markdown591.102MiB；NPP对应26.949、32.289、27.590MiB。提交内存与工作集分列，不能相互替代。

本轮MyPad内存使用WebView2 157.0.4341.46；较早的启动报告使用157.0.4341.42。旧版运行时空白私有工作集71.359MiB、60秒空闲CPU约0.103%，保留为当次测量，不能把88MiB与71MiB之间的全部差异归因于运行时更新。

## 使用方式的区别

| 关注点 | Notepad++ | MyPad当前设计及实现 |
| --- | --- | --- |
| 常用文本与查找替换 | 成熟；普通、转义、正则、多文档与目录查找 | 保留普通/转义/正则、选区、多文档查找；首版不做跨文档批量替换或全盘索引 |
| 不命名临时内容 | 可用未命名标签及会话快照/定期备份；并非没有临时内容支持 | 独立草稿库，按正文搜索，关闭标签后仍能找回，另有回收站 |
| Markdown | 可以编辑源码；渲染预览有插件方案 | 内置源码/分栏/预览；当前混合工作流内存未达标 |
| 无用功能 | 带运行、宏等菜单；本轮未拆分测量每项功能成本 | 不实现这些功能，界面更聚焦；功能少仍未带来相近的资源占用 |
| 架构 | C++、Win32 API、Scintilla原生编辑器 | Rust/Tauri、WebView2、TypeScript/CodeMirror；Rust后端不等于整个界面是原生控件 |

Notepad++的会话快照支持未保存内容恢复，但它是会话/备份机制；关闭文件或手动保存时相应的定期备份会清理。它与“关闭标签后仍长期保留并可按正文搜索的草稿库”属于不同产品体验，不能简单说Notepad++没有临时区。

## 对方案的影响

从本机实测和架构可合理推断，减少宏或运行菜单不是解决当前主要资源差距的充分措施；本轮没有对这些功能逐项剖析，不能给每项功能分配内存成本。

建议验证：**原生文本编辑控件（Scintilla一类）+ Rust/SQLite草稿服务 + 仅在打开Markdown预览时创建预览宿主**。需要按相同数据集验证其启动、纯文本资源及预览关闭后的释放，不能提前承诺具体数值。完整改写尚未执行；原设计预算未降低。

当前候选仍未整体验收通过：Markdown内存和热启动不达标；物理中文输入法、系统文件选择器、5次OS重启冷启动及无WebView2干净环境未验证。没有发送“测试全部通过”邮件。

## 证据与方法

- NPP：`output/jobs/mypad-implementation-20261111/notepadpp-comparison-20261112T081627/result.json`。
- MyPad内存与交互：`native-acceptance-performance-20261112T081224/result.json`、`benchmark-memory-blank-20261112T081256/result.json`（均在同一job目录）。
- MyPad启动：`benchmark-startup-blank-20261112T034916/result.json`。
- MyPad已安装EXE SHA256：`646c6c78d87479edc10834e732bb03311c24a96940435d7f59b00fa624ae5590`。
- NPP使用已安装版本，无插件、独立settings目录、不恢复用户会话；仅打开生成的测试文件。受保护的既有配置/会话文件哈希前后相同，测试进程已退出。这不是对用户配置目录全部内容的逐文件审计。
- 采样器已验证多个同名进程不会被覆盖；实际MyPad七进程采样的私有工作集与独立USS读数接近，但各指标仍分别保留。

官方资料：[架构](https://github.com/notepad-plus-plus/notepad-plus-plus/wiki/)、[搜索语义](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/searching.md)、[会话和定期备份](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/preferences.md#backup)、[官方插件目录中的Markdown预览方案](https://github.com/notepad-plus-plus/nppPluginList/blob/master/doc/plugin_list_x86.md)、[命令行隔离配置](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/command-prompt.md)。
