use aes_gcm::{AeadInPlace, Aes256Gcm, KeyInit, Nonce, Tag};
use argon2::{Algorithm, Argon2, Params, Version};
use std::collections::HashMap;
use zeroize::Zeroizing;

pub const MAX: usize = 36 << 20;
const HINT_MAGIC: &[u8; 8] = b"OIVAULT3";
const MAGIC: &[u8; 8] = b"OIVAULT2";
const CHUNK: usize = 256 << 10;
const HEADER: usize = 36;
const INVALID: &str = "密码错误或文件已损坏";
type Result<T> = std::result::Result<T, &'static str>;

fn allowed_hint(hint: &str) -> bool {
    hint.chars().count() <= 40
        && !hint
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}

pub fn checked_hint<'a>(password: &str, raw: &'a str) -> Result<&'a str> {
    use unicode_normalization::UnicodeNormalization;
    let hint = raw.trim();
    if hint.is_empty() {
        return Ok("");
    }
    if !allowed_hint(hint) {
        return Err("提示最多 40 个字符，不能包含控制字符。");
    }
    let normalize = |s: &str| {
        Zeroizing::new(
            s.nfkc()
                .flat_map(char::to_lowercase)
                .filter(|c| !c.is_whitespace())
                .collect::<String>(),
        )
    };
    let pass = normalize(password);
    if raw.contains(password) || (!pass.is_empty() && normalize(hint).contains(pass.as_str())) {
        return Err("提示不能包含完整密码。");
    }
    Ok(hint)
}

// The visible hint is untrusted until all GCM tags authenticate the header.
pub fn hint_from_header(data: &[u8]) -> Result<&str> {
    if data.len() < HEADER {
        return Err(INVALID);
    }
    if data.starts_with(MAGIC) {
        return Ok("");
    }
    if !data.starts_with(HINT_MAGIC) {
        return Err("格式不支持。旧版 Windows 文件请使用旧版恢复命令");
    }
    let n = u16::from_le_bytes(data.get(36..38).ok_or(INVALID)?.try_into().unwrap()) as usize;
    if !(1..=160).contains(&n) {
        return Err(INVALID);
    }
    let hint = std::str::from_utf8(data.get(38..38 + n).ok_or(INVALID)?).map_err(|_| INVALID)?;
    if !allowed_hint(hint) || hint.trim().is_empty() {
        return Err(INVALID);
    }
    Ok(hint)
}

fn cipher(password: &str, salt: &[u8]) -> Result<Aes256Gcm> {
    if password.chars().count() < 6 || password.len() > 1024 {
        return Err("密码至少 6 个字符，最多 1024 字节");
    }
    let params = Params::new(65536, 3, 4, Some(32)).map_err(|_| "参数错误")?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut *key)
        .map_err(|_| "无法生成密钥")?;
    Ok(Aes256Gcm::new((&*key).into()))
}

#[derive(Debug, PartialEq, Eq)]
pub enum RootKind {
    File,
    Directory,
}

// In-place layout: magic, salt, nonce prefix, plaintext length, ciphertext, ordered tags.
// Each block authenticates the complete header. Its index is part of its nonce.
pub fn transform(
    data: &mut Vec<u8>,
    password: &str,
    restore: bool,
    hint: &str,
    mut progress: impl FnMut(u32, u32),
) -> Result<Option<RootKind>> {
    if !restore {
        validate(data)?;
        let len = data.len();
        if len > MAX {
            return Err("归档过大");
        }
        let hint = checked_hint(password, hint)?;
        let offset = if hint.is_empty() {
            HEADER
        } else {
            38 + hint.len()
        };
        data.resize(len + offset, 0);
        data.copy_within(..len, offset);
        if hint.is_empty() {
            data[..8].copy_from_slice(MAGIC);
        } else {
            data[..8].copy_from_slice(HINT_MAGIC);
            data[36..38].copy_from_slice(&(hint.len() as u16).to_le_bytes());
            data[38..offset].copy_from_slice(hint.as_bytes());
        }
        getrandom::fill(&mut data[8..32]).map_err(|_| "无法获取系统随机数")?;
        data[32..36].copy_from_slice(&(len as u32).to_le_bytes());
        data.resize(len + offset + 16 * len.div_ceil(CHUNK), 0);
    }
    let visible = hint_from_header(data)?;
    let offset = if visible.is_empty() {
        HEADER
    } else {
        38 + visible.len()
    };
    let len = u32::from_le_bytes(data[32..36].try_into().unwrap()) as usize;
    if len == 0 || len > MAX || data.len() != offset + len + 16 * len.div_ceil(CHUNK) {
        return Err(INVALID);
    }
    let (head, body) = data.split_at_mut(offset);
    let (body, tags) = body.split_at_mut(len);
    let cipher = cipher(password, &head[8..24])?;
    let mut nonce = Nonce::default();
    nonce[..8].copy_from_slice(&head[24..32]);
    for (i, (chunk, tag)) in body
        .chunks_mut(CHUNK)
        .zip(tags.as_chunks_mut::<16>().0)
        .enumerate()
    {
        progress(i as u32, len.div_ceil(CHUNK) as u32);
        nonce[8..].copy_from_slice(&(i as u32).to_be_bytes());
        if restore {
            cipher
                .decrypt_in_place_detached(&nonce, head, chunk, Tag::from_slice(tag))
                .map_err(|_| INVALID)?;
        } else {
            tag.copy_from_slice(
                &cipher
                    .encrypt_in_place_detached(&nonce, head, chunk)
                    .map_err(|_| "加密失败")?,
            );
        }
    }
    if restore {
        let kind = validate(body)?;
        data.copy_within(offset..offset + len, 0);
        data.truncate(len);
        return Ok(Some(kind));
    }
    Ok(None)
}
const BAD: &str = "归档结构或文件名不兼容，请检查重名、特殊字符和大小";
fn component(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap()
        .trim_end()
        .to_ascii_uppercase();
    !name.is_empty()
        && name.len() <= 255
        && !name.ends_with([' ', '.'])
        && !name.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.chars().count() == 4
            && stem.ends_with([
                '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³',
            ]))
}
// Records are parent-first, UTF-8 slash paths. Reject links, traversal and
// ambiguous names before creating any plaintext on disk.
fn validate(mut buf: &[u8]) -> Result<RootKind> {
    let mut entries = HashMap::new();
    let mut root = None;
    let mut total = 0usize;
    while !buf.is_empty() {
        if buf.len() < 8 || entries.len() >= 4096 {
            return Err(BAD);
        }
        let n = u32::from_le_bytes(buf[..4].try_into().unwrap()) as usize;
        let size = u32::from_le_bytes(buf[4..8].try_into().unwrap());
        if n > 4096 || n > buf.len() - 8 {
            return Err(BAD);
        }
        let name = std::str::from_utf8(&buf[8..8 + n]).map_err(|_| BAD)?;
        let dir = size == u32::MAX;
        if !name.split('/').all(component) {
            return Err(BAD);
        }
        match name.rsplit_once('/') {
            Some((parent, _)) => {
                if entries.get(&parent.to_lowercase()) != Some(&(parent, true)) {
                    return Err(BAD);
                }
            }
            None => {
                if !entries.is_empty() {
                    return Err(BAD);
                }
                root = Some(if dir {
                    RootKind::Directory
                } else {
                    RootKind::File
                });
            }
        }
        if entries.insert(name.to_lowercase(), (name, dir)).is_some() {
            return Err(BAD);
        }
        buf = &buf[8 + n..];
        if !dir {
            if size as usize > buf.len() {
                return Err(BAD);
            }
            total += size as usize;
            if total > 32 << 20 {
                return Err(BAD);
            }
            buf = &buf[size as usize..];
        }
    }
    root.ok_or(BAD)
}
#[cfg(test)]
mod tests {
    use super::*;
    pub fn record(path: &str, body: Option<&[u8]>) -> Vec<u8> {
        [
            (path.len() as u32).to_le_bytes().as_slice(),
            &body.map_or(u32::MAX, |b| b.len() as u32).to_le_bytes(),
            path.as_bytes(),
            body.unwrap_or_default(),
        ]
        .concat()
    }
    #[test]
    fn paths() {
        for p in [
            "../x", "/x", "a\\b", "C:foo", "AUX.md", "foo.", "x/../y", "", "a\0b", "foo:bar",
        ] {
            assert!(validate(&record(p, None)).is_err())
        }
        let bad = [record("a", None), record("a/F", None), record("a/f", None)].concat();
        assert!(validate(&bad).is_err());
        assert!(validate(&record("a", Some(b"123"))[..10]).is_err());
    }
    #[test]
    fn boundaries() {
        let mut data = record("file", Some(&vec![0; 32 << 20]));
        assert!(validate(&data).is_ok());
        data[4..8].copy_from_slice(&((32u32 << 20) + 1).to_le_bytes());
        data.push(1);
        assert!(validate(&data).is_err());
        let mut entries = record("dir", None);
        for i in 1..4096 {
            entries.extend(record(&format!("dir/{i}"), None));
        }
        assert!(validate(&entries).is_ok());
        entries.extend(record("dir/end", None));
        assert!(validate(&entries).is_err());
    }
    #[test]
    fn hints() {
        let p = "Abc123";
        for invalid in ["Abc123", "前Abc123后", "abc123", "ＡｂＣ １２３"] {
            assert!(checked_hint(p, invalid).is_err());
        }
        assert!(checked_hint(p, &"字".repeat(41)).is_err());
        let plain = record("a", Some(b"text"));
        let mut data = plain.clone();
        transform(&mut data, p, false, "  我的第一辆车  ", |_, _| {}).unwrap();
        assert_eq!(hint_from_header(&data).unwrap(), "我的第一辆车");
        assert!(hint_from_header(&data[..39]).is_err());
        let mut edited = data.clone();
        edited[40] ^= 1;
        assert!(hint_from_header(&edited).is_ok());
        assert!(transform(&mut edited, p, true, "", |_, _| {}).is_err());
        assert_eq!(
            transform(&mut data, p, true, "", |_, _| {}).unwrap(),
            Some(RootKind::File)
        );
        assert_eq!(data, plain);
        transform(&mut data, p, false, "   ", |_, _| {}).unwrap();
        assert!(data.starts_with(MAGIC));
        assert_eq!(hint_from_header(&data).unwrap(), "");
    }
    #[test]
    fn roundtrip() {
        let plain = [
            record("中文", None),
            record("中文/空", None),
            record("中文/a", Some(&vec![5; CHUNK + 3])),
        ]
        .concat();
        let pass = "测试1234";
        let go = |v: &mut Vec<u8>, p: &str, r: bool| transform(v, p, r, "", |_, _| {});
        let mut a = plain.clone();
        let mut b = plain.clone();
        assert!(go(&mut plain.clone(), "12345", false).is_err());
        assert_eq!(go(&mut a, pass, false).unwrap(), None);
        go(&mut b, pass, false).unwrap();
        assert_ne!(a, b);
        assert!(go(&mut a.clone(), "wrong-password", true).is_err());
        for i in [8, 24, 32, HEADER, a.len() - 1] {
            let mut v = a.clone();
            v[i] ^= 1;
            assert!(go(&mut v, pass, true).is_err())
        }
        b.pop();
        assert!(go(&mut b, pass, true).is_err());
        assert_eq!(go(&mut a, pass, true).unwrap(), Some(RootKind::Directory));
        assert_eq!(a, plain)
    }
}
