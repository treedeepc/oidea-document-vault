#![cfg(windows)]
#[path = "../src/crypto.rs"]
mod crypto;
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn io(
    root: &Path,
    linux: bool,
    mode: &str,
    name: &str,
    input: &[u8],
    old: &[u8],
    ok: bool,
) -> Vec<u8> {
    let mut cmd;
    let dir = if linux {
        cmd = Command::new("wsl.exe");
        cmd.args([
            "-d",
            "Debian",
            "--exec",
            "python3",
            "-I",
            "-c",
            if matches!(mode, "create-note" | "update-note") {
                include_str!("../src/write_note.py")
            } else {
                include_str!("../src/io.py")
            },
        ]);
        let d = Command::new("wsl.exe")
            .args(["-d", "Debian", "--exec", "pwd"])
            .current_dir(root)
            .output()
            .unwrap();
        String::from_utf8(d.stdout).unwrap().trim().to_owned()
    } else {
        cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../src/io.ps1"),
            include_str!("../src/commit.ps1"),
        ]);
        root.to_str().unwrap().to_owned()
    };
    let path = format!("{dir}/{name}");
    let mut proc = cmd
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut text = format!(
        "{mode}\n{}\n{}\n",
        STANDARD.encode(dir),
        STANDARD.encode(path)
    );
    if matches!(mode, "save" | "extract" | "create-note" | "update-note") {
        text += &format!(
            "{}\n{}\n{}",
            STANDARD.encode(Sha256::digest(old)),
            STANDARD.encode(Sha256::digest(input)),
            STANDARD.encode(input)
        );
    }
    proc.stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let out = proc.wait_with_output().unwrap();
    assert_eq!(
        out.status.success(),
        ok,
        "{mode}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    STANDARD.decode(out.stdout).unwrap()
}

#[test]
#[ignore = "Needs Windows PowerShell and WSL Debian"]
fn both_directions() {
    for linux in [false, true] {
        let root = std::env::current_dir()
            .unwrap()
            .join(format!("target/vault-test-{}-{linux}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let name = "资料 [1]";
        let src = root.join(name);
        fs::create_dir_all(src.join("empty")).unwrap();
        let data = vec![0xfa; 300000];
        fs::write(src.join("附件.bin"), &data).unwrap();
        fs::write(src.join("empty.txt"), []).unwrap();
        let mut packed = io(&root, linux, "pack", name, &[], &[], true);
        let plain = packed.clone();
        let pass = "example-phrase-密码";
        crypto::transform(&mut packed, pass, false, "学校", |_, _| {}).unwrap();
        let conflict = root.join(format!("{name}.oivault"));
        fs::write(&conflict, b"keep").unwrap();
        io(&root, linux, "save", name, &packed, &plain, false);
        assert_eq!(fs::read(&conflict).unwrap(), b"keep");
        fs::remove_file(conflict).unwrap();
        fs::write(src.join("changed"), b"new data").unwrap();
        io(&root, linux, "save", name, &packed, &plain, false);
        assert_eq!(fs::read(src.join("changed")).unwrap(), b"new data");
        assert!(!root.join(format!("{name}.oivault")).exists());
        fs::remove_file(src.join("changed")).unwrap();
        io(&root, linux, "save", name, &packed, &plain, true);
        assert!(!src.exists());
        let archive = format!("{name}.oivault");
        let prefix = io(&root, !linux, "peek", &archive, &[], &[], true);
        assert_eq!(prefix.len(), 198);
        assert_eq!(crypto::hint_from_header(&prefix).unwrap(), "学校");
        let mut read = io(&root, !linux, "read", &archive, &[], &[], true);
        assert_eq!(packed, read);
        crypto::transform(&mut read, pass, true, "", |_, _| {}).unwrap();
        fs::create_dir(&src).unwrap();
        io(&root, !linux, "extract", &archive, &read, &packed, false);
        assert!(root.join(&archive).exists());
        fs::remove_dir(&src).unwrap();
        io(&root, !linux, "extract", &archive, &read, &packed, true);
        assert!(!root.join(&archive).exists());
        let out = &src;
        assert_eq!(fs::read(out.join("附件.bin")).unwrap(), data);
        assert!(out.join("empty").is_dir());
        assert_eq!(fs::metadata(out.join("empty.txt")).unwrap().len(), 0);
        assert_eq!(fs::read(src.join("附件.bin")).unwrap(), data);
        let single = "demo.rs";
        fs::write(root.join(single), b"fn main() {}").unwrap();
        let mut bytes = io(&root, linux, "pack", single, &[], &[], true);
        let original = bytes.clone();
        crypto::transform(&mut bytes, pass, false, "", |_, _| {}).unwrap();
        io(&root, linux, "save", single, &bytes, &original, true);
        assert!(!root.join(single).exists());
        let file = "demo.rs.oivault";
        let prefix = io(&root, !linux, "peek", file, &[], &[], true);
        assert_eq!(crypto::hint_from_header(&prefix).unwrap(), "");
        let mut copy = io(&root, !linux, "read", file, &[], &[], true);
        crypto::transform(&mut copy, pass, true, "", |_, _| {}).unwrap();
        io(&root, !linux, "extract", file, &copy, &bytes, true);
        assert!(!root.join(file).exists());
        assert_eq!(fs::read(root.join(single)).unwrap(), b"fn main() {}");
        for _ in 0..20 {
            if fs::remove_dir_all(&root).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        assert!(!root.exists());
    }
}

#[test]
#[ignore = "Needs Windows PowerShell and WSL Debian"]
fn encrypted_note_never_writes_a_plain_file_and_refuses_stale_updates() {
    let root = std::env::current_dir()
        .unwrap()
        .join(format!("target/note-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let name = "工作计划.md.oivault";
    let first = b"OIVAULT3first-ciphertext";
    let second = b"OIVAULT3second-ciphertext";
    for linux in [true, false] {
        io(&root, linux, "create-note", name, first, b"", true);
        io(&root, linux, "create-note", name, second, b"", false);
        io(&root, !linux, "update-note", name, second, first, true);
        io(&root, linux, "update-note", name, first, first, false);
        assert_eq!(fs::read(root.join(name)).unwrap(), second);
        assert_eq!(root.read_dir().unwrap().count(), 1);
        fs::remove_file(root.join(name)).unwrap();
    }
    fs::remove_dir(root).unwrap();
}
