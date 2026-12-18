# Document Vault

**Keep project notes beside your work and protect a private file or folder with a password.**

Document Vault uses ordinary Markdown files in OpenIDEA. Use the home page to link design notes, keep a daily journal, and store screenshots alongside your notes. You can also encrypt a file or folder in any trusted project without creating a vault.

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

## Start a notebook

- **New project** — Choose **New Project → 文档库** in OpenIDEA 0.1.61.
- **Empty or existing project** — Choose **Tools → Document Vault → Initialize Vault**. The plugin adds a home page and examples for notes, journal entries, and attachments. It skips files that already exist.
- **Daily use** — Right-click a folder and choose **Document Vault → New Note**. Use **Find Note** to search by filename or path. **Open Home** returns to `首页.md`.

## Protect a file or folder

Save and close the files first. Right-click a file or subfolder in the project tree and choose **Document Vault: Encrypt**. Enter and confirm a password of at least six characters. A hint is optional. **Anyone with the file can read the hint.** Keep private details out of it.

Encrypting `docs/drafts` replaces that folder with `docs/drafts.oivault`. Open the encrypted file to display the password dialog, or right-click it and choose **Document Vault: Decrypt**. Cancel to leave it encrypted. If a hint exists, it appears below the password field. After successful decryption, the folder replaces the encrypted file. Decrypted files open automatically in the editor. Restoring a folder leaves its files closed. An existing destination blocks the operation.

## Before you start

- Back up important files. A forgotten password cannot be reset. Encryption does not remove earlier copies from Git, editor history, or backups.
- Select up to 32 MiB of content and 4,096 entries per operation. The project root and symbolic links are excluded. The plugin preserves file contents and folder structure. Permissions and timestamps are not preserved.
- File operations use Windows PowerShell on Windows and Python 3 on macOS and Linux. For a WSL project, grant access to Python 3 in the Linux environment.
