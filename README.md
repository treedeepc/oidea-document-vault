# Document Vault for OpenIDEA

[English](README.md) · [简体中文](README.zh-CN.md) · [Overview](docs/plugin-overview.md) · [Release notes](CHANGELOG.md)

**Organize Markdown notes, journal entries, and attachments alongside your project. Protect a file or an entire folder with a password.**

[TreeDeep](https://treedeep.cn) · `treedeep.vault` · 0.1.10

## Note tags

Right-click a plain Markdown file and choose Document Vault → Edit Tags. Separate tags with commas or clear the field to remove them. Use Tools → Document Vault → Find by Tag to open a note. Code Atlas can group notes by the same YAML tags.

```yaml
---
title: 读书笔记
tags: [项目, 读书]
aliases: [阅读记录]
date: 2026-12-18
---
```

Tag search reads plain Markdown files only, up to 5,000 notes, 1 MiB per file and 32 MiB in total. You can type tags inside an unlocked encrypted note. They are not indexed.

## Using Document Vault, Code Atlas and Markdown Exporter together

Open `首页.md` in **Document Vault** and link a note with `[First note](笔记/第一篇笔记.md)`. Right-click the home page or folder in the project tree and choose **Atlas: Analyze Current** to inspect links and backlinks. Open the note you want to share and use **Markdown Exporter** to create a PDF, PNG, editable Word document or offline HTML.

Each plugin works independently. They share ordinary Markdown files in the project. Encrypted `.oivault` files are excluded from analysis and export.

## Encrypted notes

In initialized vaults, New Note creates encrypted notes by default. Turn this off in Document Vault → Global Password. Ordinary projects, existing files and starter templates are unchanged. To protect an existing Markdown file, close it and use Encrypt in the project tree.

Enter the original password to edit an encrypted note. Ctrl+S or ⌘S writes only ciphertext. Names and hints remain visible. Hide the .oivault suffix is enabled by default and can be turned off in plugin settings. Compatible IDE builds display Plan.md with a lock and release the session when you close the editor. Older builds show Plan.md.oivault, the actual filename. Click 载入笔记 after unlocking, then save and click 释放密钥 before closing. Use the explicit Decrypt action to restore plaintext.

Editing supports single UTF-8 Markdown files up to 1 MiB without NUL characters. Keep edits open if a save reports an external change. Avoid concurrent writers. Text and passwords are present in memory while editing. OS swap, clipboard history and other programs are outside this protection.

## Global password and shortcuts

With a trusted project open, search Settings for Document Vault → Global Password. Use Manage Global Password to set, replace or clear it. When encrypting, confirm the target to use the saved password or choose a different password. Each decryption requires manual entry of the original password. Keep previous passwords for existing archives.

Set an optional global hint of up to 40 characters. Leave both password fields blank to edit just the hint. When encrypting with the global password, edit or clear the suggested hint for each file. The hint is public in the archive and cannot contain the full password. Decryption shows only the hint saved in that archive.

Windows uses current-user DPAPI, macOS uses Keychain, and Linux uses /usr/bin/secret-tool with an unlocked Secret Service. Without that tool, libkeyutils can retain the password in the user keyring until reboot. WSL and remote hosts have separate credentials. Manual entry remains available without a credential store.

Press Ctrl+Alt+Shift+X to encrypt or Ctrl+Alt+Shift+D to decrypt (⌘⌥⇧X or ⌘⌥⇧D on macOS). Encryption uses the supplied project tree selection. If the shortcut supplies no path, choose a folder, a file, or the current file when available. Cancel to stop.

## Install

Download the signed [Document Vault package](https://github.com/treedeepc/oidea-document-vault/releases). Install it from disk in OpenIDEA's plugin settings and check the publisher ID `treedeep`. Requires plugin API 1.24 (OpenIDEA 0.1.61).

Choose **New Project → 文档库** to start a vault. On OpenIDEA 0.1.60, use [Document Vault 0.1.1](https://github.com/treedeepc/oidea-document-vault/releases/tag/v0.1.1).

On hosts with Tools submenu support, expand Tools → Document Vault for the vault commands. On stock 0.1.61, click Document Vault to open the command picker.

Creating or initializing a vault adds a `.treedeep-vault` project marker at the root. It contains only the plugin ID so the marketplace can recognize the vault. Existing markers are preserved.

Open an empty or existing project and choose **Tools → Document Vault → Initialize Vault**. You can also right-click the project root and choose **Document Vault → Document Vault: Initialize Vault**. Existing files are skipped.

## Write and find notes

Open Home takes you to `首页.md`. New Note creates a Markdown file in the selected folder or in `笔记` by default. Find Note lists up to 5,000 ordinary and 5,000 encrypted Markdown files with their paths. The starter files, password dialog, and some runtime messages are currently in Chinese.

## Encrypt and decrypt

In a trusted project, save and close the files and pause other writers. Right-click a file or subfolder in the project tree and choose **Document Vault: Encrypt**. You can do this without initializing a vault. Enter and confirm a password of at least six characters. An optional hint may contain up to 40 characters. Anyone with the archive can read the hint. It must not contain the entire password.

Encryption replaces the selected item with a single `.oivault` file. For files other than encrypted Markdown notes, open the archive to bring up the password dialog automatically. Cancel to keep it encrypted, or use the Decrypt button on the locked tab to try again. Successful decryption restores the original contents and removes the encrypted file. The restored name comes from removing the final `.oivault` suffix. Decrypted files open automatically in the editor. Restoring a folder leaves its files closed. An existing destination blocks the operation. The current window is checked for unsaved changes.

For archives created by early Windows account builds, use **Tools → Document Vault → Recover Legacy Windows Archive** on the original computer under the original Windows account. This command keeps the archive and writes to a new `.restored` directory.

## Limits and recovery

- Keep a separate backup. Passwords cannot be reset. A folder operation takes multiple steps, so interruption can leave temporary files or both versions. Check the results before retrying.
- File names, Git history, editor caches, and earlier backups can still reveal information. Removal does not securely erase data.
- Each selection may contain up to 32 MiB of file contents and 4,096 entries. The archive including paths may occupy up to 36 MiB. Project roots, symbolic links, reparse points, and incompatible names are excluded. Contents and folder structure are preserved. Permissions, executable bits, ACLs, timestamps, extended attributes, and resource forks are not preserved.
- File operations require Windows PowerShell or Python 3 on macOS and Linux. For remote projects the plugin runs on the project host. Only use trusted hosts.

## File format

Argon2id v1.3 derives the AES-256-GCM key from the UTF-8 password with 64 MiB of memory, three iterations, and four lanes. The password is not written to settings or passed to the file helper.

The 36-byte OIVAULT2 header contains an eight-byte identifier, a 16-byte random salt, an eight-byte random nonce prefix, and a four-byte little-endian plaintext length. Files with hints use OIVAULT3, which adds a two-byte little-endian length and the UTF-8 hint. Each 256 KiB chunk authenticates the full header. The nonce combines the prefix and a four-byte big-endian chunk index starting at zero. The 16-byte tags follow the ciphertext in chunk order.

Records list parents first. Each contains a little-endian 32-bit path length and file size, a UTF-8 relative path, and the file contents. The size marker for directories is `0xffffffff`.

## Build and test

Install Rust with the `wasm32-wasip2` target and Python 3.11 or later. Run `cargo test --release --lib`. With the OpenIDEA 0.1.61 CLI (API 1.24) on PATH, run `python package.py` to build a local package. Publishers can sign it with `python package.py --key <path-to-publisher-key>`. Keep the key outside this repository. On Windows, run `python tests/archive.py` for legacy recovery. With Debian WSL installed, run `cargo test --release --test cross -- --ignored` to test both directions.

## Permissions

- `project.read` and `project.write` let the plugin find notes, initialize the vault, and create Markdown files.
- `editor.read` identifies the archive opened in the editor and helps check for unsaved changes.
- Optional `process:powershell.exe` on Windows or `process:python3` on macOS and Linux runs file helpers to read binary data and replace files and folders during encryption and decryption. PowerShell also recovers legacy Windows archives. Grant these permissions only on trusted hosts.

## License

[MIT](LICENSE) © 2026 TreeDeep. See [third-party notices](NOTICE.md).
