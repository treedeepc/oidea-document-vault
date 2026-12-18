# 文档库 · Document Vault

[English](README.md) · [简体中文](README.zh-CN.md) · [插件简介](docs/plugin-overview.zh-CN.md) · [更新日志](CHANGELOG.zh-CN.md)

**用 Markdown 整理项目笔记、日记和附件，用密码保护单个文件或整个目录。**

[TreeDeep](https://treedeep.cn) · `treedeep.vault` · 0.1.3

## 安装与使用

下载[文档库签名包](https://github.com/treedeepc/oidea-document-vault/releases)，从 OpenIDEA 插件设置中选择从磁盘安装，核对发布者 ID `treedeep`。适用于 OpenIDEA 0.1.61（插件 API 1.24）。

选择“新建项目 → 文档库”创建文档项目。使用 OpenIDEA 0.1.60 时，请安装[文档库 0.1.1](https://github.com/treedeepc/oidea-document-vault/releases/tag/v0.1.1)。

支持工具子菜单的 OpenIDEA 可从“工具 → 文档库”直接展开五个命令。官方 0.1.61 仍通过点击“文档库”打开命令列表。

新建或初始化文档库时会在项目根目录生成 `.treedeep-vault` 项目标记，已有同名文件会保留。新标记只包含插件 ID，方便插件市场识别文档库。

打开空项目或已有项目，从“工具 → 文档库 → 初始化文档库”补充示例，也可右键项目根目录，选择“文档库 → 文档库：初始化文档库”。已有的同名文件会保留。

首页是一个 Markdown 文件，笔记、日记和附件分别存放在普通目录中。右键目录可新建笔记。「查找笔记」按名称和路径筛选最多 5000 个未忽略的 .md 文件。

## 直接加密和解密

任何已打开的受信任项目均可使用，不需要初始化文档库。Windows 使用系统 powershell.exe，macOS 和 Linux 需 python3。Debian WSL 项目在 Debian 端运行，需要授予对应程序的进程权限。插件读取当前窗口的编辑状态，发现相关文件未保存会停止。操作前请保存并关闭相关文档，暂停同步和其他写入。

1. 在项目树右键单个文件或子目录，选「文档库：加密」。目录有多项操作时先展开「文档库」子菜单。输入并确认至少 6 个字符的密码。成功后仅留下同级的 原名.oivault，含目录时全部内容合并为一个密文。
2. 打开 `.oivault` 文件会自动弹出解密窗口。取消后密文保持不变，可点击文件页中的“解密”重试，也可以右键选择“文档库：解密”。验证成功后恢复为去掉最后一个 .oivault 的名称，移除密文。单个文件解密成功后会在编辑器中自动打开。解密目录时只恢复目录内容。遇到同名文件或目录不会覆盖。
3. 早期测试版的 Windows 账户副本需回到原电脑原账户，在「工具 → 文档库 → 恢复旧版 Windows 账户副本」迁移。此兼容命令保留旧密文并输出到 .restored 目录。

加密时可填最多 40 个字符的密码提示。提示以明文保存在密文文件头，任何拿到文件的人都能读取，请勿填入敏感信息。提示不能包含完整密码。解密时如有提示，会显示在密码框下方，输入密码并通过认证后才能确认提示未被篡改。

请先用测试文件验证，重要资料另存安全备份。密码遗失无法重置。程序先校验目标内容和源内容，再移除旧文件。目录操作涉及多次文件系统修改，异常中断可能留下临时文件、部分原件或两种文件。文件名、Git 历史、编辑器缓存和已有备份不受保护，删除也不等于物理擦除。

## 范围

- 文件内容总计最多 32 MiB，含所选项最多 4096 项，带路径信息的归档最多 36 MiB。拒绝项目根、符号链接、重解析点和跨平台不兼容的名称。仅处理普通文件内容和目录结构。权限、可执行位、ACL、时间戳、扩展属性及资源叉等元数据不保留。
- Rust 核心使用 Argon2id v1.3（64 MiB，3 次，4 路）派生 AES-256-GCM 密钥。密码按 UTF-8 原样处理，不写入配置，也不发给文件读写进程。远程项目的插件运行在项目所在主机，只在可信环境使用。
- 留空时使用 OIVAULT2。填写提示时使用 OIVAULT3，在固定头后增加 2 字节小端提示字节数和 UTF-8 提示，整个扩展头参与每块认证。
- OIVAULT2 的 36 字节头依次为 8 字节标识、16 字节随机盐、8 字节随机前缀、4 字节小端明文长度。每 256 KiB 分块，前缀拼接从 0 开始的 4 字节大端序号作为 nonce，完整头为附加认证数据。密文后按序存放各块的 16 字节标签。明文记录按父目录在前排列，每项为小端 u32 路径字节数、小端 u32 文件长度（目录为 0xffffffff）、UTF-8 相对路径、文件内容。

## 构建和验证

需要 Rust、wasm32-wasip2 和 Python 3.11+。运行 `cargo test --release --lib`。将支持 API 1.24 的 openidea-plugin 加入 PATH 后，运行 `python package.py` 构建本地包。发布者可用 `python package.py --key <密钥路径>` 签名，密钥请保存在仓库外。Windows 上可用 python tests/archive.py 验证旧版恢复。装有 Debian WSL 时用 cargo test --release --test cross -- --ignored 验证双向替换。

## 权限说明

- `project.read` 和 `project.write` 用于查找笔记、初始化文档库和创建 Markdown 文件。
- `editor.read` 用于识别打开的密文，并辅助检查未保存的更改。
- Windows 可选授权 `process:powershell.exe`，macOS 和 Linux 可选授权 `process:python3`。加解密时，插件通过这些脚本读取二进制数据、替换文件和目录。PowerShell 还用于恢复旧版 Windows 密文。请仅在受信任的主机上授予这些权限。

## 许可证

[MIT](LICENSE) © 2026 TreeDeep。另见[第三方声明](NOTICE.md)。
