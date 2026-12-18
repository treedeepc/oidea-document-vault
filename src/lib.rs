mod credential;
mod crypto;
mod dialog;
use base64::{Engine, engine::general_purpose::STANDARD};
use dialog::Pending;
use openidea_plugin::{
    Error, Invocation, NotificationLevel, PickItem, Plugin, Project, host, register_plugin,
};

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/files.rs"));
#[derive(Default)]
pub struct Main {
    pending: Option<Pending>,
}
register_plugin!(Main, views);

fn create(p: &Project, path: &str, body: &str) -> Result<(), Error> {
    if p.exists(path)? {
        return Err(Error::Invalid(format!("已存在，未覆盖：{path}")));
    }
    p.write_file(path, body)
}

fn selected(ctx: &Invocation) -> Result<String, Error> {
    let paths = ctx.selected_paths();
    if paths.len() != 1 {
        return Err(Error::Invalid("请在项目树右键选择一个文件或目录".into()));
    }
    Ok(paths[0].replace('\\', "/"))
}

fn run(id: &str, ctx: &Invocation) -> Result<(), Error> {
    let p = ctx.project().ok_or("请先打开项目")?;
    let root = p.root()?.replace('\\', "/");
    let root = root.trim_end_matches('/');
    let home = format!("{root}/首页.md");
    match id {
        "vault-tools" => {
            let items = [
                PickItem::new("init", "初始化文档库"),
                PickItem::new("home", "打开首页"),
                PickItem::new("new-note", "新建笔记"),
                PickItem::new("find", "查找笔记"),
                PickItem::new("legacy", "恢复旧版 Windows 账户副本"),
            ];
            match host::pick("文档库", &items)?.as_deref() {
                Some(id @ ("init" | "home" | "new-note" | "find" | "legacy")) => run(id, ctx),
                None => Ok(()),
                _ => Err(Error::Invalid("无效的选择".into())),
            }
        }
        "init" => {
            if !host::confirm(
                "初始化文档库",
                "在当前项目补充首页、笔记、日记和附件示例，跳过同名文件。",
            )? {
                return Ok(());
            }
            for &(name, body) in FILES {
                let path = format!("{root}/{name}");
                if !p.exists(&path)? {
                    create(&p, &path, body)?;
                }
            }
            host::open_editor(&home, None)
        }
        "home" => host::open_editor(&home, None),
        "new-note" => {
            let folder = if ctx.selected_paths().is_empty() {
                format!("{root}/笔记")
            } else {
                selected(ctx)?
            };
            let Some(title) = host::input("笔记名称（无需扩展名）", None)? else {
                return Ok(());
            };
            let title = title.trim().trim_end_matches(".md").trim();
            if title.is_empty()
                || title.ends_with('.')
                || title.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
                || title.chars().any(char::is_control)
            {
                return Err(Error::Invalid("请输入有效的笔记名称".into()));
            }
            let path = format!("{folder}/{title}.md");
            create(&p, &path, &format!("# {title}\n\n"))?;
            host::open_editor(&path, None)
        }
        "find" => {
            let mut files = p.find_files("**/*.md", 5000)?;
            files.sort();
            let items: Vec<_> = files
                .iter()
                .enumerate()
                .map(|(i, path)| {
                    PickItem::new(&i.to_string(), path.rsplit('/').next().unwrap())
                        .description(path.strip_prefix(root).unwrap_or(path))
                })
                .collect();
            if items.is_empty() {
                return Err(Error::Invalid("没有找到 Markdown 笔记".into()));
            }
            if let Some(key) = host::pick("查找笔记", &items)? {
                let path = key
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| files.get(index))
                    .ok_or("无效的选择")?;
                host::open_editor(path, None)?
            }
            Ok(())
        }
        "legacy" => {
            let path = if ctx.selected_paths().is_empty() {
                let files = p.find_files("**/*.oivault", 5000)?;
                let items: Vec<_> = files
                    .iter()
                    .enumerate()
                    .map(|(i, x)| PickItem::new(&i.to_string(), x))
                    .collect();
                let Some(key) = host::pick("旧版账户副本", &items)? else {
                    return Ok(());
                };
                key.parse::<usize>()
                    .ok()
                    .and_then(|i| files.get(i))
                    .ok_or("无效的选择")?
                    .clone()
            } else {
                selected(ctx)?
            };
            if root.as_bytes().get(1) != Some(&b':') {
                return Err(Error::Invalid("仅支持 Windows 本地项目".into()));
            }
            if !host::confirm(
                "旧版 Windows 副本",
                &format!("{path}\n仅恢复旧版账户加密副本，明文将写入同级 .restored 目录。"),
            )? {
                return Ok(());
            }
            let args = vec![
                "-NoLogo".into(),
                "-NoProfile".into(),
                "-NonInteractive".into(),
                "-Command".into(),
                include_str!("archive.ps1").into(),
            ];
            let input = format!(
                "{}\n{}\n{}",
                "restore",
                STANDARD.encode(root),
                STANDARD.encode(&path)
            );
            let result = p.run_process("powershell.exe", &args, Some(&input))?;
            if result.status != Some(0) {
                return Err(Error::Failed(format!(
                    "操作失败，请检查文件大小、同名目标和账户。{}",
                    result.stderr.chars().take(250).collect::<String>()
                )));
            }
            host::notify(
                NotificationLevel::Info,
                "文档库",
                &format!("已恢复明文至 {path}.restored"),
            );
            Ok(())
        }
        _ => Err(Error::NotFound(id.into())),
    }
}
impl Plugin for Main {
    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        _: Option<&str>,
    ) -> Result<Option<String>, Error> {
        if matches!(id, "protect" | "restore" | "manage-password") {
            return self.prompt(id, ctx).map(|_| None);
        }
        if let Err(e) = run(id, ctx) {
            if !matches!(e, Error::Cancelled) {
                host::notify(NotificationLevel::Error, "文档库", &e.to_string())
            }
            return Err(e);
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;
    fn setup() -> MockHost {
        let h = MockHost::install().with_capabilities(&["project.read", "project.write"]);
        h.set_project_root(Some("C:/project"));
        h
    }
    #[test]
    fn new_and_duplicate() {
        let h = setup();
        for success in [true, false] {
            h.answer_next_prompt(Some(&["中文.md"]));
            assert_eq!(run("new-note", &h.invocation()).is_ok(), success)
        }
        assert_eq!(
            h.invocation()
                .project()
                .unwrap()
                .read_file("C:/project/笔记/中文.md")
                .unwrap(),
            "# 中文\n\n"
        );
    }
    #[test]
    fn invalid_name() {
        let h = setup();
        h.answer_next_prompt(Some(&["../escape"]));
        assert!(run("new-note", &h.invocation()).is_err());
    }
    #[test]
    fn cancel_encryption_without_editor() {
        let h = setup();
        h.answer_next_prompt(Some(&["folder"]));
        h.answer_next_prompt(None);
        let mut plugin = Main::default();
        plugin.prompt("protect", &h.invocation()).unwrap();
        assert!(plugin.pending.is_none());
        assert!(h.process_runs().is_empty());
    }
    #[test]
    fn tools_picker_initializes_or_cancels() {
        let h = setup();
        let project = h.invocation().project().unwrap();
        h.answer_next_prompt(None);
        run("vault-tools", &h.invocation()).unwrap();
        assert!(!project.exists("C:/project/首页.md").unwrap());
        h.answer_next_prompt(Some(&["init"]));
        h.answer_next_prompt(Some(&["yes"]));
        run("vault-tools", &h.invocation()).unwrap();
        assert!(project.exists("C:/project/首页.md").unwrap());
    }
    #[test]
    fn initialize_twice() {
        let h = setup();
        let project = h.invocation().project().unwrap();
        project
            .write_file("C:/project/首页.md", "私人首页")
            .unwrap();
        for _ in 0..2 {
            h.answer_next_prompt(Some(&["yes"]));
            run("init", &h.invocation()).unwrap();
        }
        assert_eq!(project.read_file("C:/project/首页.md").unwrap(), "私人首页");
        assert_eq!(
            project.read_file("C:/project/.treedeep-vault").unwrap(),
            "treedeep.vault\n"
        );
        for &(name, body) in &FILES[1..] {
            assert_eq!(
                project.read_file(&format!("C:/project/{name}")).unwrap(),
                body
            )
        }
    }
    #[test]
    fn initialize_keeps_existing_vault_marker() {
        let h = setup();
        let project = h.invocation().project().unwrap();
        let marker = "C:/project/.treedeep-vault";
        project.write_file(marker, "existing").unwrap();
        h.answer_next_prompt(Some(&["yes"]));
        run("init", &h.invocation()).unwrap();
        assert_eq!(project.read_file(marker).unwrap(), "existing");
    }
    #[test]
    fn find() {
        let h = setup();
        h.add_file("笔记/文档.md", "x");
        h.answer_next_prompt(Some(&["0"]));
        run("find", &h.invocation()).unwrap();
    }
}
