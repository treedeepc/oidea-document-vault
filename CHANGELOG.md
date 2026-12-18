# Release Notes

## 0.1.10 · 2026-12-18

- Edit Markdown tags in YAML front matter and find notes by tag. Code Atlas can show notes with shared tags. Encrypted notes are excluded from tag search.

## 0.1.9 · 2026-12-18

- Added a guide to organizing notes from the vault home page, reviewing links in Code Atlas and sharing documents with Markdown Exporter. Clarified the scope of encrypted files.

## 0.1.8 · 2026-12-18

- Edit encrypted Markdown notes in memory and save ciphertext directly. New Note encrypts by default in initialized vaults. Added an option to hide the .oivault suffix.
- OpenIDEA 0.1.61 shows the full suffix in Project. Click 载入笔记 after unlocking. Automatic loading, session cleanup and shorter Project labels require a host with documentSessions support.

## 0.1.7 · 2026-12-18

- The encryption shortcut now lets you choose a folder or file when the IDE supplies no selection. It no longer defaults to the last open file.

## 0.1.6 · 2026-12-18

- Use the global password only for encryption. Each decryption requires manual entry of the original password and still shows the archive’s hint.

## 0.1.5 · 2026-12-18

- Set an optional global hint of up to 40 characters. Leave both password fields blank to edit just the hint. When encrypting with the global password, edit or clear the suggested hint for each file. The hint is public in the archive and cannot contain the full password. Decryption shows only the hint saved in that archive.

## 0.1.4 · 2026-12-18

- Manage a global password in plugin settings. Override it per operation and keep old passwords for existing archives.
- Encrypt and decrypt with Ctrl+Alt+Shift+X / D (⌘⌥⇧X / D on macOS).

## 0.1.3 · 2026-12-18

- New and initialized vaults include a `.treedeep-vault` project marker for marketplace suggestions.
- Decrypted files open automatically in the editor. Restoring a folder leaves its files closed.
- On hosts with Tools submenu support, expand Tools → Document Vault for all five commands. On stock 0.1.61, click Document Vault to open the command picker.

## 0.1.2 · 2026-12-18

- Choose New Project → 文档库 to create a home page and folders for notes, journals and attachments. Requires plugin API 1.24 (OpenIDEA 0.1.61). Use version 0.1.1 on OpenIDEA 0.1.60.

- Tools now has one Document Vault… entry that opens a picker for the five vault actions.
- Right-click a folder in the project tree and choose Document Vault → Document Vault: Initialize Vault. This initializes the project root and skips existing files.

## 0.1.1 · 2026-12-18

- Supports OpenIDEA 0.1.60 with plugin API 1.23. Open an empty or existing project and choose **Tools → Document Vault: Initialize Vault**. This release omits the New Project template.
- Keeps file and folder encryption, password hints, and the automatic password dialog when opening an `.oivault` file. The archive format is unchanged.

## 0.1.0 · 2026-12-18

- Create a Markdown vault from New Project or initialize an existing project. Link documents from a home page, keep journal entries and attachments, and find notes by name or path.
- Encrypt a file or folder in any trusted project. Encryption replaces the selection with one `.oivault` file. Decryption restores the contents and removes the encrypted file.
- Open an `.oivault` file to bring up the password dialog. Cancel without modifying the archive and retry from its tab.
- Set an optional password hint of up to 40 characters. The hint is visible before decryption and cannot contain the full password.
- Use the same archive format on Windows, macOS, and Linux. Recover early Windows account archives with a separate command.
- Includes English and Simplified Chinese plugin descriptions and release notes. Requires OpenIDEA plugin API 1.24 and the project generator extension.
