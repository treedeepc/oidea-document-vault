use super::*;
use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};
const ENCRYPT: &str = "vault-encrypt";
const DECRYPT: &str = "vault-decrypt";
pub(super) struct Pending {
    root: String,
    path: String,
    restore: bool,
    token: String,
    hint: String,
}

impl Main {
    pub(super) fn prompt(&mut self, id: &str, ctx: &Invocation) -> Result<(), Error> {
        self.prompt_path(id, ctx, selected(ctx)?)
    }

    fn prompt_path(&mut self, id: &str, ctx: &Invocation, path: String) -> Result<(), Error> {
        if self.pending.is_some() {
            return Err(Error::Invalid("请先关闭已打开的密码窗口".into()));
        }
        let root = ctx
            .project()
            .ok_or("请先打开项目")?
            .root()?
            .replace('\\', "/");
        if (id == "restore") != path.ends_with(".oivault")
            || path.ends_with("/.oivault")
            || root.starts_with("//")
        {
            return Err(Error::Invalid(
                "请选择项目内的普通文件、目录或对应的 .oivault 文件".into(),
            ));
        }
        if root.trim_end_matches('/') == path.trim_end_matches('/') {
            return Err(Error::Invalid("请选择项目内的文件或子目录".into()));
        }
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).map_err(|_| Error::Failed("无法生成随机数".into()))?;
        let job = Pending {
            root,
            path,
            restore: id == "restore",
            token: STANDARD.encode(nonce),
            hint: String::new(),
        };
        self.pending = Some(job);
        let result = host::reveal_view(if id == "restore" { DECRYPT } else { ENCRYPT });
        if result.is_err() {
            self.pending = None;
        }
        result
    }
}
impl Views for Main {
    fn render(&mut self, _: &str, _: Option<Viewport>, _: &Invocation) -> Result<View, Error> {
        Ok(View::message("文档库"))
    }
    fn handle(&mut self, view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        if view == "vault-archive" {
            // Use the binary editor's own attachment, never the tree selection or a path supplied by JS.
            if matches!(event, ViewEvent::Message(ref text) if text=="unlock") {
                let path = ctx
                    .editor()
                    .ok_or("无法获取加密文件路径")?
                    .path()
                    .replace('\\', "/");
                if let Err(e) = self.prompt_path("restore", ctx, path) {
                    host::notify(NotificationLevel::Error, "文档库", &e.to_string());
                }
            }
            return Ok(());
        }
        if !matches!(view, ENCRYPT | DECRYPT)
            || self
                .pending
                .as_ref()
                .is_some_and(|job| job.restore != (view == DECRYPT))
        {
            return Ok(());
        }
        if event.closed() {
            self.pending = None;
            return Ok(());
        }
        let ViewEvent::Message(text) = event else {
            return Ok(());
        };
        let text = Zeroizing::new(text);
        let p = ctx.project().ok_or("项目已关闭")?;
        let Some(job) = self.pending.as_mut() else {
            return host::post_view_message(view, "expired");
        };
        if p.root()?.replace('\\', "/") != job.root {
            return host::post_view_message(view, "expired");
        }
        if *text == "ready" {
            if job.restore {
                let mut prefix = Vec::new();
                match job.transfer(&p, "peek", &mut prefix, None).and_then(|()| {
                    crypto::hint_from_header(&prefix).map_err(|e| Error::Invalid(e.into()))
                }) {
                    Ok(hint) => job.hint = hint.to_owned(),
                    Err(e) => {
                        return host::post_view_message(
                            view,
                            &serde_json::json!({"blocked":e.to_string()}).to_string(),
                        );
                    }
                }
            }
            return host::post_view_message(
                view,
                &serde_json::json!({"path":job.path,"restore":job.restore,"token":job.token,"hint":job.hint})
                    .to_string(),
            );
        }
        let Some((token, password)) = text.split_once('\n') else {
            return Ok(());
        };
        if token != job.token {
            return host::post_view_message(view, "expired");
        }
        let Some((password, hint)) = password.split_once('\n') else {
            return host::post_view_message(view, "expired");
        };
        match job.execute(&p, password, hint) {
            Ok(restored) => {
                let path = std::mem::take(&mut job.path);
                self.pending = None;
                let done = host::post_view_message(view, "done");
                report_success(&path, restored);
                done
            }
            Err(e) => host::post_view_message(
                view,
                &serde_json::json!({"error":e.to_string()}).to_string(),
            ),
        }
    }
}
fn report_success(path: &str, restored: Option<crypto::RootKind>) {
    let Some(kind) = restored else {
        host::notify(
            NotificationLevel::Info,
            "文档库",
            &format!("已加密：{path}.oivault"),
        );
        return;
    };
    let target = path.strip_suffix(".oivault").unwrap_or(path);
    if kind == crypto::RootKind::File
        && let Err(err) = host::open_editor(target, None)
    {
        host::notify(
            NotificationLevel::Warning,
            "文档库",
            &format!("已解密，但无法自动打开 {target}：{err}"),
        );
        return;
    }
    host::notify(
        NotificationLevel::Info,
        "文档库",
        &format!("已解密：{target}"),
    );
}

impl Pending {
    fn execute(
        &self,
        p: &Project,
        password: &str,
        hint: &str,
    ) -> Result<Option<crypto::RootKind>, Error> {
        if !self.restore {
            crypto::checked_hint(password, hint).map_err(|e| Error::Invalid(e.into()))?;
        }
        self.check_editors()?;
        let task = host::begin_task("文档库 · 密码保护", false);
        let mut data = Zeroizing::new(Vec::with_capacity(crypto::MAX + (1 << 20)));
        self.transfer(
            p,
            if self.restore { "read" } else { "pack" },
            &mut data,
            None,
        )?;
        if self.restore
            && crypto::hint_from_header(&data).map_err(|e| Error::Invalid(e.into()))? != self.hint
        {
            return Err(Error::Invalid(
                "文件提示已更改，请重新打开解密窗口。".into(),
            ));
        }
        let before = STANDARD.encode(Sha256::digest(&data));
        task.report(0, None, Some("从密码派生密钥"));
        let restored = crypto::transform(&mut data, password, self.restore, hint, |done, total| {
            task.report(done, Some(total), Some("处理文档"))
        })
        .map_err(|e| Error::Invalid(e.into()))?;
        task.report(0, None, Some("写入新目标"));
        self.transfer(
            p,
            if self.restore { "extract" } else { "save" },
            &mut data,
            Some(&before),
        )?;
        Ok(restored)
    }

    fn check_editors(&self) -> Result<(), Error> {
        let src = self.path.to_lowercase();
        let base = src.strip_suffix(".oivault").unwrap_or(&src);
        for e in host::open_editors()? {
            let path = e.path.replace('\\', "/").to_lowercase();
            if e.dirty && (path == src || path == base || path.starts_with(&format!("{base}/"))) {
                return Err(Error::Invalid("请先保存未保存的文档".into()));
            }
        }
        Ok(())
    }
    fn transfer(
        &self,
        p: &Project,
        mode: &str,
        data: &mut Vec<u8>,
        before: Option<&str>,
    ) -> Result<(), Error> {
        let win = self.root.as_bytes().get(1) == Some(&b':');
        let cmd = if win {
            host::Command::new("powershell.exe").args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("io.ps1"),
                include_str!("commit.ps1"),
            ])
        } else {
            host::Command::new("python3").args(["-I", "-c", include_str!("io.py")])
        };
        let child = host::start_stream(
            &cmd,
            Some(p),
            Some(host::ProcessOptions {
                max_output_bytes: Some(52 << 20),
                buffer_bytes: Some(2 << 20),
            }),
        )?;
        child.write(&format!(
            "{mode}\n{}\n{}\n",
            STANDARD.encode(self.root.trim_end_matches('/')),
            STANDARD.encode(&self.path)
        ))?;
        let reading = matches!(mode, "pack" | "read" | "peek");
        if let Some(hash) = before {
            self.check_editors()?;
            child.write(&format!(
                "{hash}\n{}\n",
                STANDARD.encode(Sha256::digest(&*data))
            ))?;
            for block in data.chunks(3 * 65536) {
                let encoded = Zeroizing::new(STANDARD.encode(block));
                child.write(&encoded)?;
            }
        }
        child.close_stdin()?;
        let mut carry = Zeroizing::new(String::new());
        loop {
            let mut chunk = child.wait(500)?;
            if reading {
                carry.push_str(&chunk.stdout);
                chunk.stdout.zeroize();
                let n = carry.len() / 4 * 4;
                if !carry.is_ascii() || data.len() + n / 4 * 3 > crypto::MAX + (1 << 20) {
                    return Err(Error::Invalid("归档过大或内容无效".into()));
                }
                STANDARD
                    .decode_vec(&carry.as_bytes()[..n], data)
                    .map_err(|_| Error::Invalid("文件读取不完整".into()))?;
                let tail = carry[n..].to_owned();
                carry.zeroize();
                carry.push_str(&tail);
            }
            if let Some(code) = chunk.status {
                if code != 0 || !carry.is_empty() {
                    return Err(Error::Failed(
                        "文件操作失败，请检查同名目标、文件变化、权限、链接、32 MiB 和 4096 项限制。若中断请检查同级临时文件。"
                            .into(),
                    ));
                }
                return Ok(());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;
    #[test]
    fn only_restored_files_open_in_the_editor() {
        let h = MockHost::install().with_capabilities(&["project.read", "editor.read"]);
        h.set_project_root(Some("/work"));
        h.open_editor("/work/current.md", "markdown", "current", &[]);
        h.add_file("笔记.md", "restored");
        h.select_paths(&["/work/other.oivault"]);
        report_success("/work/笔记.md", None);
        report_success("/work/folder.oivault", Some(crypto::RootKind::Directory));
        assert_eq!(h.editor_text(), "current");
        assert!(
            h.notifications()
                .iter()
                .all(|n| matches!(n.level, NotificationLevel::Info))
        );
        report_success("/work/笔记.md.oivault", Some(crypto::RootKind::File));
        assert_eq!(h.editor_text(), "restored");
        report_success("/work/missing.oivault", Some(crypto::RootKind::File));
        assert!(matches!(
            h.notifications().last().unwrap().level,
            NotificationLevel::Warning
        ));
        assert_eq!(h.editor_text(), "restored");
    }

    #[test]
    fn archive_opens_once_and_cancellation_allows_retry() {
        let host = MockHost::install().with_capabilities(&[
            "project.read",
            "editor.read",
            "project.write",
        ]);
        host.set_project_root(Some("C:/project"));
        host.select_paths(&["C:/project/wrong.oivault"]);
        host.open_editor("C:/project/selected.oivault", "binary", "", &[]);
        let mut plugin = Main::default();
        let request = || ViewEvent::Message("unlock".into());
        plugin
            .handle("vault-archive", request(), &host.invocation())
            .unwrap();
        assert_eq!(
            plugin.pending.as_ref().unwrap().path,
            "C:/project/selected.oivault"
        );
        assert!(plugin.pending.as_ref().unwrap().restore);
        plugin
            .handle("vault-archive", request(), &host.invocation())
            .unwrap();
        assert_eq!(host.revealed_views(), [DECRYPT]);
        plugin
            .handle(
                DECRYPT,
                ViewEvent::Other {
                    kind: "closed".into(),
                    data: String::new(),
                },
                &host.invocation(),
            )
            .unwrap();
        assert!(plugin.pending.is_none());
        plugin
            .handle("vault-archive", request(), &host.invocation())
            .unwrap();
        assert_eq!(host.revealed_views(), [DECRYPT, DECRYPT]);
        assert!(host.process_runs().is_empty());
    }
}
