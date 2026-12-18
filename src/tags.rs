use super::{frontmatter::header, *};
use std::collections::BTreeMap;
const LIMIT: u64 = 1024 * 1024;

fn tags(text: &str) -> Result<Vec<String>, Error> {
    let Some(h) = header(text)? else {
        return Ok(Vec::new());
    };
    let Some((_, values)) = h.field("tags")? else {
        return Ok(Vec::new());
    };
    if values.iter().any(|s| s.contains([',', '，', '、'])) {
        return Err(Error::Invalid("标签名不能含分隔符".into()));
    }
    Ok(values)
}

fn replace(text: &str, input: &str) -> Result<String, Error> {
    let mut tokens = Vec::new();
    for val in input.split([',', '，', '、']) {
        let tag = val.trim().trim_start_matches('#').trim();
        if tag.is_empty() || tokens.contains(&tag) {
            continue;
        }
        if tag.chars().count() > 64
            || tag.chars().any(char::is_control)
            || tag.contains(['[', ']', '{', '}'])
            || tokens.len() >= 64
        {
            return Err(Error::Invalid(
                "最多 64 个标签，每个不超过 64 字，请勿使用括号或控制字符".into(),
            ));
        }
        tokens.push(tag);
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let field = if tokens.is_empty() {
        String::new()
    } else {
        format!("tags: {}{nl}", serde_json::to_string(&tokens).unwrap())
    };
    let mut result = text.to_owned();
    if let Some(h) = header(text)? {
        let range = h
            .field("tags")?
            .map(|v| v.0)
            .unwrap_or(h.content.start..h.content.start);
        result.replace_range(range, &field);
    } else if !field.is_empty() {
        let start = text.len() - text.trim_start_matches('\u{feff}').len();
        result.insert_str(start, &format!("---{nl}{field}---{nl}"));
    }
    if tags(&result)? != tokens || result.len() > LIMIT as usize {
        return Err(Error::Invalid(
            "无法安全更新标签，请检查文档格式及大小".into(),
        ));
    }
    Ok(result)
}

pub fn edit(p: &Project, path: &str) -> Result<(), Error> {
    if !matches!(
        path.rsplit_once('.').map(|v| v.1),
        Some("md" | "MD" | "markdown" | "MARKDOWN")
    ) || p.stat(path)?.size > LIMIT
    {
        return Err(Error::Invalid(
            "请选择 1 MiB 以内的普通 Markdown 笔记".into(),
        ));
    }
    let original = p.read_file(path)?;
    if original.contains(['\0', '\u{fffd}']) {
        return Err(Error::Invalid("无法可靠读取笔记编码".into()));
    }
    let existing = tags(&original)?.join("，");
    let Some(input) = host::input("编辑标签（用逗号分隔，清空可移除标签）", Some(&existing))?
    else {
        return Ok(());
    };
    if input == existing {
        return Ok(());
    }
    let updated = replace(&original, &input)?;
    if original == updated {
        return Ok(());
    }
    if p.read_file(path)? != original
        || host::open_editors()?
            .iter()
            .any(|e| e.dirty && e.path.replace('\\', "/").eq_ignore_ascii_case(path))
    {
        return Err(Error::Invalid(
            "笔记已变化或尚未保存，请保存后重新编辑标签".into(),
        ));
    }
    p.write_file(path, &updated)?;
    host::notify(NotificationLevel::Info, "文档库", "标签已更新");
    Ok(())
}

pub fn find(p: &Project) -> Result<(), Error> {
    let mut grouped = BTreeMap::<String, Vec<String>>::new();
    let mut count = 0;
    let mut skipped = 0;
    let mut remaining = 32 * LIMIT;
    let mut paths = std::collections::BTreeSet::new();
    for glob in ["**/*.md", "**/*.MD", "**/*.markdown", "**/*.MARKDOWN"] {
        paths.extend(p.find_files(glob, 5000)?);
    }
    for path in paths {
        count += 1;
        if count > 5000 {
            skipped += 1;
            break;
        }
        let Ok(stat) = p.stat(&path) else {
            skipped += 1;
            continue;
        };
        if stat.size > LIMIT || stat.size > remaining {
            skipped += 1;
            continue;
        }
        remaining -= stat.size;
        let Ok(names) = p.read_file(&path).and_then(|text| tags(&text)) else {
            skipped += 1;
            continue;
        };
        for name in names {
            let files = grouped.entry(name).or_default();
            if files.last() != Some(&path) {
                files.push(path.clone());
            }
        }
    }
    if skipped != 0 {
        host::notify(
            NotificationLevel::Info,
            "文档库",
            "部分文件因大小、数量、读取或元数据格式限制已跳过。",
        );
    }
    let groups: Vec<_> = grouped.into_iter().collect();
    if groups.is_empty() {
        return Err(Error::Invalid(
            "没有找到标签。请右键 Markdown 笔记选择“编辑标签”。".into(),
        ));
    }
    let items: Vec<_> = groups
        .iter()
        .enumerate()
        .map(|(i, (name, paths))| {
            PickItem::new(&i.to_string(), &format!("#{name} · {} 篇", paths.len()))
        })
        .collect();
    let Some(choice) = host::pick("按标签查找", &items)? else {
        return Ok(());
    };
    let (name, files) = choice
        .parse::<usize>()
        .ok()
        .and_then(|i| groups.get(i))
        .ok_or("选择无效")?;
    let items: Vec<_> = files
        .iter()
        .enumerate()
        .map(|(i, path)| PickItem::new(&i.to_string(), path))
        .collect();
    if let Some(key) = host::pick(&format!("#{name}"), &items)? {
        let path = key
            .parse::<usize>()
            .ok()
            .and_then(|i| files.get(i))
            .ok_or("选择无效")?;
        host::open_editor(path, None)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_metadata_body_bom_and_newlines() {
        let s = "\u{feff}---\r\ntitle: 测试\r\ntags:\r\n  - 项目\r\n  - 历史\r\ndate: 2026-12-18\r\n---\r\n# 正文";
        assert_eq!(tags(s).unwrap(), ["项目", "历史"]);
        let t = replace(s, "读书，项目,项目").unwrap();
        assert_eq!(tags(&t).unwrap(), ["读书", "项目"]);
        assert_eq!(
            replace(&t, "").unwrap(),
            s.replace("tags:\r\n  - 项目\r\n  - 历史\r\n", "")
        );
        assert_eq!(
            tags(&replace("# 正文", "学习, 英语").unwrap()).unwrap(),
            ["学习", "英语"]
        );
        assert!(replace("---\ntags: [x]\ntags: [y]\n---\n正文", "z").is_err());
        assert!(replace("---\ntags: [a]\n正文", "z").is_err());
    }
}
