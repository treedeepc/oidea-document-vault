use super::*;
use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};
const SETTINGS: &str = "vault-password";
const ENCRYPT: &str = "vault-encrypt";
const DECRYPT: &str = "vault-decrypt";
pub(super) struct Pending {
    note: Option<notes::Mode>,
    view: &'static str,
    saved: credential::Credential,
    root: String,
    path: String,
    restore: bool,
    token: String,
    hint: String,
}

fn encryption_target(ctx: &Invocation) -> Result<Option<String>, Error> {
    let root = ctx
        .project()
        .ok_or("请先打开项目")?
        .root()?
        .replace('\\', "/");
    let current = ctx
        .editor()
        .map(|e| e.path().replace('\\', "/"))
        .filter(|path| {
            !path.ends_with(".oivault")
                && path.starts_with(&format!("{}/", root.trim_end_matches('/')))
        });
    let mut items = vec![
        PickItem::new("folder", "选择目录…"),
        PickItem::new("file", "选择文件…"),
    ];
    if let Some(path) = &current {
        items.push(PickItem::new("current", "当前文件").description(path));
    }
    let path = match host::pick("选择加密目标", &items)?.as_deref() {
        Some("folder") => host::pick_directory("选择要加密的目录", Some(&root))?,
        Some("file") => host::pick_file(
            "选择要加密的文件",
            &openidea_plugin::FileDialog {
                save: false,
                name: None,
                filters: vec![],
            },
        )?,
        Some("current") => current,
        None => None,
        _ => return Err(Error::Invalid("无效的选择".into())),
    };
    Ok(path.map(|p| p.replace('\\', "/").trim_end_matches('/').to_owned()))
}

impl Main {
    pub(super) fn prompt(&mut self, id: &str, ctx: &Invocation) -> Result<(), Error> {
        let path = if id == "manage-password" {
            String::new()
        } else if !ctx.selected_paths().is_empty() {
            selected(ctx)?
        } else if id == "protect" {
            let Some(path) = encryption_target(ctx)? else {
                return Ok(());
            };
            path
        } else {
            let current = ctx.editor().map(|e| e.path().replace('\\', "/"));
            if let Some(path) = current.filter(|path| path.ends_with(".oivault")) {
                path
            } else {
                let p = ctx.project().ok_or("请先打开项目")?;
                let files = p.find_files("**/*.oivault", 5000)?;
                let choices: Vec<_> = files
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.ends_with(".oivault"))
                    .map(|(i, f)| PickItem::new(&i.to_string(), f))
                    .collect();
                if choices.is_empty() {
                    return Err(Error::Invalid(
                        "请在项目树中右键选择对应的文件或目录".into(),
                    ));
                }
                let Some(index) = host::pick("选择要解密的文件", &choices)? else {
                    return Ok(());
                };
                files
                    .get(index.parse::<usize>().map_err(|_| "无效的选择")?)
                    .ok_or("无效的选择")?
                    .replace('\\', "/")
            }
        };
        self.prompt_path(id, ctx, path)
    }

    pub(super) fn prompt_path(
        &mut self,
        id: &str,
        ctx: &Invocation,
        path: String,
    ) -> Result<(), Error> {
        if self.pending.is_some() {
            return Err(Error::Invalid("请先关闭已打开的密码窗口".into()));
        }
        let root = ctx
            .project()
            .ok_or("请先打开项目")?
            .root()?
            .replace('\\', "/");
        let note = match id {
            "edit-note" => Some(notes::Mode::Edit),
            "create-note" => Some(notes::Mode::Create),
            _ => None,
        };
        if id != "manage-password"
            && ((id == "restore" || note.is_some()) != path.ends_with(".oivault")
                || path.ends_with("/.oivault")
                || path.split('/').any(|part| matches!(part, "." | ".."))
                || root.starts_with("//")
                || !path.starts_with(&format!("{}/", root.trim_end_matches('/'))))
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
        let view = match id {
            "manage-password" => SETTINGS,
            "restore" | "edit-note" => DECRYPT,
            _ => ENCRYPT,
        };
        let job = Pending {
            note,
            view,
            saved: Default::default(),
            root,
            path,
            restore: view == DECRYPT,
            token: STANDARD.encode(nonce),
            hint: String::new(),
        };
        self.pending = Some(job);
        let result = host::reveal_view(view);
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
                if let Err(e) = self.prompt_path(
                    if path.ends_with(".md.oivault") {
                        "edit-note"
                    } else {
                        "restore"
                    },
                    ctx,
                    path,
                ) {
                    host::notify(NotificationLevel::Error, "文档库", &e.to_string());
                }
            }
            return Ok(());
        }
        if !matches!(view, ENCRYPT | DECRYPT | SETTINGS)
            || self.pending.as_ref().is_some_and(|job| job.view != view)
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
            let settings = view == SETTINGS;
            if settings
                || (view == ENCRYPT && host::setting_bool("useGlobalPassword") != Some(false))
            {
                match credential::load(&job.root) {
                    Ok(saved) => job.saved = saved,
                    Err(_) if settings => {
                        return host::post_view_message(
                            view,
                            &serde_json::json!({"blocked":credential::UNAVAILABLE,"settings":true})
                                .to_string(),
                        );
                    }
                    Err(_) => job.saved = Default::default(),
                }
            }
            return host::post_view_message(
                view,
                &serde_json::json!({"note":job.note.is_some(),"session":job.saved.session,"settings":settings,"saved":job.saved.password.is_some(),"path":job.path,"restore":job.restore,"token":job.token,"hint":job.hint,"defaultHint":if job.restore {""} else {&job.saved.hint}})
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
        if view == SETTINGS {
            let (new_password, default_hint) = match password {
                "set" => {
                    let (pwd, hint) = hint.split_once('\n').unwrap_or((hint, ""));
                    (Some(pwd), hint)
                }
                "hint" if job.saved.password.is_some() => {
                    (job.saved.password.as_ref().map(|p| p.as_str()), hint)
                }
                "clear" if job.saved.password.is_some() && hint.is_empty() => (None, ""),
                _ => return host::post_view_message(view, "expired"),
            };
            let saving = new_password.is_some();
            let result = if let Some(current) = &job.saved.password {
                crypto::checked_hint(current, default_hint)
                    .map_err(|e| Error::Invalid(e.into()))
                    .map(|_| ())
            } else {
                Ok(())
            };
            if let Err(e) =
                result.and_then(|_| credential::update(&job.root, new_password, default_hint))
            {
                return host::post_view_message(
                    view,
                    &serde_json::json!({"error":e.to_string()}).to_string(),
                );
            }
            self.pending = None;
            host::notify(
                NotificationLevel::Info,
                "文档库",
                if saving {
                    "已保存全局密码"
                } else {
                    "已清除全局密码"
                },
            );
            return host::post_view_message(view, "done");
        }
        if job.restore && password.is_empty() {
            return host::post_view_message(view, r#"{"error":"请输入加密时使用的密码。"}"#);
        }
        let password = if password.is_empty() {
            let Some(saved) = &job.saved.password else {
                return host::post_view_message(view, "expired");
            };
            saved.as_str()
        } else {
            password
        };
        if let Some(mode) = job.note {
            let file = notes::File {
                root: job.root.clone(),
                path: job.path.clone(),
            };
            let public = if job.restore { &job.hint } else { hint };
            if let Err(e) = self.notes.open(mode, file, &p, password, public) {
                return host::post_view_message(
                    view,
                    &serde_json::json!({"error":e.to_string()}).to_string(),
                );
            }
            self.pending = None;
            return host::post_view_message(view, "done");
        }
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
        notes::File {
            path: self.path.clone(),
            root: self.root.clone(),
        }
        .check_editors()?;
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

    fn transfer(
        &self,
        p: &Project,
        mode: &str,
        data: &mut Vec<u8>,
        before: Option<&str>,
    ) -> Result<(), Error> {
        notes::File {
            path: self.path.clone(),
            root: self.root.clone(),
        }
        .transfer(p, mode, data, before)
    }
}
impl notes::File {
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
    pub(super) fn transfer(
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
            let script = if matches!(mode, "create-note" | "update-note") {
                include_str!("write_note.py")
            } else {
                include_str!("io.py")
            };
            host::Command::new("python3").args(["-I", "-c", script])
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
    fn encryption_uses_tree_selection_or_explicit_picker_never_stale_editor() {
        let h = MockHost::install().with_capabilities(&["project.read", "editor.read"]);
        h.set_project_root(Some("/work"));
        h.open_editor("/work/old.md", "markdown", "old", &[]);
        let run = || {
            let mut plugin = Main::default();
            plugin.run_command("protect", &h.invocation(), None)?;
            Ok::<_, Error>(plugin.pending.map(|job| job.path))
        };
        h.select_paths(&["/work/docs"]);
        assert_eq!(run().unwrap().as_deref(), Some("/work/docs"));
        h.select_paths(&["/work/docs", "/work/other"]);
        assert!(run().is_err());
        h.select_paths(&[]);
        h.answer_next_prompt(None);
        assert_eq!(run().unwrap(), None);
        h.answer_next_prompt(Some(&["folder"]));
        h.answer_next_prompt(None);
        assert_eq!(run().unwrap(), None);
        h.answer_next_prompt(Some(&["folder"]));
        h.answer_next_prompt(Some(&["/work/笔记/"]));
        assert_eq!(run().unwrap().as_deref(), Some("/work/笔记"));
        h.answer_next_prompt(Some(&["file"]));
        h.answer_next_prompt(Some(&["/work/new.md"]));
        assert_eq!(run().unwrap().as_deref(), Some("/work/new.md"));
        for path in ["/work", "/outside", "/work/../outside"] {
            h.answer_next_prompt(Some(&["folder"]));
            h.answer_next_prompt(Some(&[path]));
            assert!(run().is_err());
        }
    }

    #[test]
    fn global_password_is_private_optional_and_checked_for_hints() {
        let h = MockHost::install().with_capabilities(&[
            "project.read",
            "editor.read",
            "process:python3",
        ]);
        h.set_project_root(Some("/work"));
        h.open_editor("/work/active.md", "markdown", "active", &[]);
        h.on_process("python3", |args, input| {
            assert_eq!(input, Some("get\n\n"));
            assert!(!args.join("").contains("test-phrase"));
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: STANDARD.encode("test-phrase"),
                stderr: String::new(),
            })
        });
        let mut plugin = Main::default();
        let message = |m: &str| ViewEvent::Message(m.into());
        h.answer_next_prompt(Some(&["current"]));
        plugin
            .run_command("protect", &h.invocation(), None)
            .unwrap();
        plugin
            .handle(ENCRYPT, message("ready"), &h.invocation())
            .unwrap();
        assert!(h.process_runs()[0].cwd.is_none());
        let payload = &h.view_messages()[0].1;
        assert!(!payload.contains("test-phrase"));
        let json: serde_json::Value = serde_json::from_str(payload).unwrap();
        assert_eq!(json["path"], "/work/active.md");
        assert_eq!(json["saved"], true);
        let token = json["token"].as_str().unwrap();
        plugin
            .handle(
                ENCRYPT,
                message(&format!("{token}\n\nTest-Phrase!")),
                &h.invocation(),
            )
            .unwrap();
        assert!(h.view_messages().last().unwrap().1.contains("完整密码"));
        h.set_setting("useGlobalPassword", "false");
        let mut other = Main::default();
        h.answer_next_prompt(Some(&["current"]));
        other.prompt("protect", &h.invocation()).unwrap();
        other
            .handle(ENCRYPT, message("ready"), &h.invocation())
            .unwrap();
        assert!(other.pending.unwrap().saved.password.is_none());
        assert_eq!(h.process_runs().len(), 1);
    }

    #[test]
    fn updating_only_the_hint_keeps_the_password_and_rejects_disclosure() {
        let h = MockHost::install().with_capabilities(&["project.read", "process:python3"]);
        h.set_project_root(Some("/work"));
        h.on_process("python3", |_, input| {
            let stdout = match input.unwrap() {
                "get\n\n" => format!("session:{}", STANDARD.encode("my-pass\nschool")),
                value => {
                    assert_eq!(
                        value,
                        format!("set\n{}\n", STANDARD.encode("my-pass\nnew hint"))
                    );
                    String::new()
                }
            };
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout,
                stderr: String::new(),
            })
        });
        let mut plugin = Main::default();
        plugin.prompt("manage-password", &h.invocation()).unwrap();
        let message = |m: &str| ViewEvent::Message(m.into());
        plugin
            .handle(SETTINGS, message("ready"), &h.invocation())
            .unwrap();
        let payload = &h.view_messages()[0].1;
        assert!(!payload.contains("my-pass"));
        let json: serde_json::Value = serde_json::from_str(payload).unwrap();
        assert_eq!(json["defaultHint"], "school");
        let token = json["token"].as_str().unwrap();
        for invalid in [
            "hint\nmy-PASS",
            "set\nnew-password\nnew-password",
            "hint\n12345678901234567890123456789012345678901",
        ] {
            plugin
                .handle(
                    SETTINGS,
                    message(&format!("{token}\n{invalid}")),
                    &h.invocation(),
                )
                .unwrap();
            assert_eq!(h.process_runs().len(), 1);
        }
        plugin
            .handle(
                SETTINGS,
                message(&format!("{token}\nhint\nnew hint")),
                &h.invocation(),
            )
            .unwrap();
        assert_eq!(h.process_runs().len(), 2);
        assert!(plugin.pending.is_none());
    }

    #[test]
    fn settings_require_the_right_view_token_and_valid_password() {
        let h = MockHost::install().with_capabilities(&["project.read", "process:powershell.exe"]);
        h.set_project_root(Some("C:/project"));
        h.on_process("powershell.exe", |args, input| {
            assert!(!args.join("").contains("only-test"));
            let status = match input.unwrap() {
                "get\n\n" => 3,
                "set\nb25seS10ZXN0\n" => 0,
                _ => panic!("unexpected credential request"),
            };
            Ok(openidea_plugin::ProcessOutput {
                status: Some(status),
                stdout: String::new(),
                stderr: String::new(),
            })
        });
        let mut plugin = Main::default();
        plugin
            .run_command("manage-password", &h.invocation(), None)
            .unwrap();
        let message = |m: &str| ViewEvent::Message(m.into());
        plugin
            .handle(SETTINGS, message("ready"), &h.invocation())
            .unwrap();
        let token = plugin.pending.as_ref().unwrap().token.clone();
        let set = format!("{token}\nset\nonly-test");
        plugin
            .handle(ENCRYPT, message(&set), &h.invocation())
            .unwrap();
        plugin
            .handle(SETTINGS, message("other\nset\nonly-test"), &h.invocation())
            .unwrap();
        plugin
            .handle(
                SETTINGS,
                message(&format!("{token}\nset\nshort")),
                &h.invocation(),
            )
            .unwrap();
        assert_eq!(h.process_runs().len(), 1);
        plugin
            .handle(SETTINGS, message(&set), &h.invocation())
            .unwrap();
        assert_eq!(h.process_runs().len(), 2);
        assert!(plugin.pending.is_none());
        assert!(
            h.view_messages()
                .iter()
                .all(|(_, s)| !s.contains("only-test"))
        );
    }
    #[test]
    fn decryption_never_accepts_a_saved_password_even_with_a_blank_submission() {
        let h = MockHost::install().with_capabilities(&["project.read", "editor.read"]);
        h.set_project_root(Some("/work"));
        h.set_setting("useGlobalPassword", "true");
        h.open_editor("/work/test.oivault", "binary", "", &[]);
        for selected in [false, true] {
            if selected {
                h.select_paths(&["/work/test.oivault"]);
            }
            let mut plugin = Main::default();
            plugin
                .run_command("restore", &h.invocation(), None)
                .unwrap();
            let job = plugin.pending.as_mut().unwrap();
            job.saved.password = Some(Zeroizing::new("test-phrase".to_owned()));
            let msg = format!("{}\n\n", job.token);
            plugin
                .handle(DECRYPT, ViewEvent::Message(msg), &h.invocation())
                .unwrap();
            assert!(
                h.view_messages()
                    .last()
                    .unwrap()
                    .1
                    .contains("请输入加密时使用的密码")
            );
            assert!(plugin.pending.is_some());
            assert!(h.process_runs().is_empty());
        }
    }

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
