//! Encrypted Markdown sessions. The IDE persists ContentTab's initial data, so
//! only an empty, read-only shell may be passed to open_content_tab.
use super::*;
use openidea_plugin::{ContentAction, ContentTab, ContentTabAction, ContentTabReply};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use zeroize::Zeroizing;

const LIMIT: usize = 1 << 20;
const EXPIRED: &str = "请从项目树重新解锁笔记。";
const CONFLICT: &str =
    "保存失败，密文可能已在外部更改、移动或被锁定。请保留当前编辑内容并检查文件。";

#[derive(Clone, Copy)]
pub enum Mode {
    Create,
    Edit,
}

pub struct File {
    pub root: String,
    pub path: String,
}

#[derive(Default)]
pub struct Sessions(HashMap<String, Session>);

struct Session {
    file: File,
    password: Zeroizing<String>,
    hint: String,
    hash: String,
    initial: Option<Zeroizing<String>>,
    clean: [u8; 32],
    crlf: bool,
    bom: bool,
}

fn check(text: &str) -> Result<(), Error> {
    if text.len() > LIMIT || text.contains('\0') {
        return Err(Error::Invalid(
            "仅支持不含空字符、最多 1 MiB 的 UTF-8 Markdown 笔记。".into(),
        ));
    }
    Ok(())
}

fn encode(name: &str, text: &str, password: &str, hint: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    check(text)?;
    let mut buf = Zeroizing::new(Vec::with_capacity(name.len() + text.len() + 256));
    buf.extend_from_slice(&(name.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(text.len() as u32).to_le_bytes());
    buf.extend_from_slice(name.as_bytes());
    buf.extend_from_slice(text.as_bytes());
    crypto::transform(&mut buf, password, false, hint, |_, _| {})
        .map_err(|e| Error::Invalid(e.into()))?;
    Ok(buf)
}

fn decode(data: &mut Vec<u8>, password: &str, hint: &str) -> Result<Zeroizing<String>, Error> {
    if data.len() > LIMIT + 8192 {
        return Err(Error::Invalid("加密笔记过大，请使用右键解密。".into()));
    }
    if crypto::hint_from_header(data).map_err(|e| Error::Invalid(e.into()))? != hint {
        return Err(Error::Invalid("提示已变更，请重新打开。".into()));
    }
    if crypto::transform(data, password, true, "", |_, _| {})
        .map_err(|e| Error::Invalid(e.into()))?
        != Some(crypto::RootKind::File)
    {
        return Err(Error::Invalid("目录请使用右键解密。".into()));
    }
    // transform has authenticated the entire archive and validated its record boundaries.
    let n = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
    if !data[8..8 + n].ends_with(b".md") {
        return Err(Error::Invalid("非 Markdown 归档，请右键解密。".into()));
    }
    let text =
        std::str::from_utf8(&data[8 + n..]).map_err(|_| "此笔记不是 UTF-8 文本，请右键解密。")?;
    check(text)?;
    Ok(Zeroizing::new(text.to_owned()))
}

impl File {
    fn name(&self) -> Result<&str, Error> {
        self.path
            .rsplit('/')
            .next()
            .and_then(|n| n.strip_suffix(".oivault"))
            .filter(|n| n.ends_with(".md") && n.len() > 3)
            .ok_or_else(|| Error::Invalid("无效的加密笔记路径".into()))
    }
}

pub fn display_name(path: &str, hide: bool) -> &str {
    if hide {
        path.strip_suffix(".oivault").unwrap_or(path)
    } else {
        path
    }
}

fn shell(key: String, name: &str) -> ContentTab {
    ContentTab {
        key,
        title: name.into(),
        file_name: Some(name.into()),
        language: Some("markdown".into()),
        read_only: true,
        content: String::new(),
        actions: vec![
            ContentAction {
                id: "encrypted-load".into(),
                label: "载入笔记".into(),
                ..Default::default()
            },
            ContentAction {
                id: "save".into(),
                label: "加密保存".into(),
                primary: true,
                save: true,
                ..Default::default()
            },
            ContentAction {
                id: "encrypted-close".into(),
                label: "释放密钥".into(),
                ..Default::default()
            },
        ],
    }
}
impl Sessions {
    pub fn open(
        &mut self,
        mode: Mode,
        file: File,
        p: &Project,
        password: &str,
        hint: &str,
    ) -> Result<(), Error> {
        if self.0.len() >= 32 {
            return Err(Error::Invalid("请先结束其他加密笔记的编辑会话。".into()));
        }
        let name = file.name()?;
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| Error::Failed("无法创建编辑会话".into()))?;
        let key = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random);
        let mut tab = shell(key.clone(), name);
        if host::setting_bool("hideArchiveSuffix") == Some(false) {
            tab.title = format!("{name}.oivault");
        }
        let _task = host::begin_task("文档库 · 打开笔记", false);
        let (text, hash) = match mode {
            Mode::Create => {
                let text = Zeroizing::new(format!("# {}\n\n", &name[..name.len() - 3]));
                let mut data = encode(name, &text, password, hint)?;
                file.transfer(p, "create-note", &mut data, Some("-"))?;
                (text, STANDARD.encode(Sha256::digest(&*data)))
            }
            Mode::Edit => {
                let mut data = Zeroizing::new(Vec::new());
                file.transfer(p, "read", &mut data, None)?;
                let hash = STANDARD.encode(Sha256::digest(&*data));
                (decode(&mut data, password, hint)?, hash)
            }
        };
        let bom = text.starts_with('\u{feff}');
        let crlf = text.contains("\r\n");
        let initial = Zeroizing::new(
            text.strip_prefix('\u{feff}')
                .unwrap_or(&text)
                .replace("\r\n", "\n"),
        );
        host::open_content_tab(&tab).map_err(|_| {
            Error::Failed("无法打开编辑器。磁盘上已保留密文，请从项目树重新打开。".into())
        })?;
        self.0.insert(
            key,
            Session {
                file,
                password: Zeroizing::new(password.to_owned()),
                hint: hint.to_owned(),
                hash,
                clean: Sha256::digest(initial.as_bytes()).into(),
                initial: Some(initial),
                crlf,
                bom,
            },
        );
        Ok(())
    }

    pub fn action(&mut self, action: ContentTabAction, ctx: &Invocation) {
        let text = Zeroizing::new(action.content);
        let result = self.dispatch(&action.key, &action.action, &text, ctx);
        let reply = result.unwrap_or_else(|e| ContentTabReply {
            saved: Some(false),
            error: Some(e.to_string()),
            ..Default::default()
        });
        let _ = host::reply_content_tab(&action.request_id, &reply);
    }

    fn dispatch(
        &mut self,
        key: &str,
        action: &str,
        text: &str,
        ctx: &Invocation,
    ) -> Result<ContentTabReply, Error> {
        let session = self.0.get_mut(key).ok_or(EXPIRED)?;
        let mut reply = ContentTabReply::default();
        if action == "encrypted-close"
            && (text.is_empty()
                || session.clean == <[u8; 32]>::from(Sha256::digest(text.as_bytes())))
        {
            self.0.remove(key);
            reply.read_only = Some(true);
            reply.status = Some("已释放密钥，请关闭标签。".into());
            return Ok(reply);
        }
        let p = ctx.project().ok_or(EXPIRED)?;
        if p.root()?.replace('\\', "/") != session.file.root {
            return Err(Error::Invalid(EXPIRED.into()));
        }
        match action {
            "encrypted-load" if text.is_empty() => {
                let mut initial = session.initial.take().ok_or("笔记已载入，请勿重复载入。")?;
                reply.content = Some(std::mem::take(&mut *initial));
                reply.read_only = Some(false);
                reply.status = Some("已解锁 · 仅保存密文".into());
            }
            "save" if session.initial.is_none() => {
                check(text)?;
                let mut body = Zeroizing::new(String::new());
                if session.bom {
                    body.push('\u{feff}');
                }
                if session.crlf {
                    body.push_str(&Zeroizing::new(text.replace('\n', "\r\n")));
                } else {
                    body.push_str(text);
                }
                let _task = host::begin_task("文档库 · 加密保存", false);
                let mut data = encode(
                    session.file.name()?,
                    &body,
                    &session.password,
                    &session.hint,
                )?;
                session
                    .file
                    .transfer(&p, "update-note", &mut data, Some(&session.hash))
                    .map_err(|_| Error::Failed(CONFLICT.into()))?;
                session.hash = STANDARD.encode(Sha256::digest(&*data));
                session.clean = Sha256::digest(text.as_bytes()).into();
                reply.saved = Some(true);
                reply.status = Some("已加密保存".into());
            }
            "encrypted-close" => return Err(Error::Invalid("请先加密保存并关闭标签页。".into())),
            _ => return Err(Error::Invalid(EXPIRED.into())),
        }
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_shell_and_label_only_suffix() {
        let tab = shell("random-session".into(), "工作.md");
        assert!(tab.read_only && tab.content.is_empty());
        assert_eq!(display_name("工作.md.oivault", true), "工作.md");
        assert_eq!(display_name("工作.md.oivault", false), "工作.md.oivault");
        assert_eq!(display_name("工作.oivault.md", true), "工作.oivault.md");
        assert_eq!(display_name("a.oivault.oivault", true), "a.oivault");
        assert!(check(&"a".repeat(LIMIT + 1)).is_err());
        assert!(check("a\0b").is_err());
    }

    #[test]
    fn authenticated_note_roundtrip_and_wrong_password() {
        let mut data = encode("工作.md", "正文\r\n", "密码-test", "提示").unwrap();
        assert_eq!(crypto::hint_from_header(&data).unwrap(), "提示");
        assert!(decode(&mut data.clone(), "wrong-password", "提示").is_err());
        assert!(decode(&mut data.clone(), "密码-test", "changed").is_err());
        assert_eq!(
            &*decode(&mut data, "密码-test", "提示").unwrap(),
            "正文\r\n"
        );
    }

    #[test]
    fn helper_arguments_fit_host_limit() {
        for script in [
            include_str!("io.ps1"),
            include_str!("commit.ps1"),
            include_str!("io.py"),
            include_str!("write_note.py"),
        ] {
            assert!(script.len() <= 4096);
        }
    }
}
