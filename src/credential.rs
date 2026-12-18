use super::*;
use zeroize::{Zeroize, Zeroizing};

pub const UNAVAILABLE: &str =
    "无法访问系统凭据。请检查进程权限，Linux 需安装 secret-tool 并解锁密钥环。";

pub fn valid(password: &str) -> bool {
    password.chars().count() >= 6 && password.len() <= 1024 && !password.contains(['\n', '\r'])
}

#[derive(Default)]
pub struct Credential {
    pub password: Option<Zeroizing<String>>,
    pub session: bool,
    pub hint: String,
}

pub fn load(root: &str) -> Result<Credential, Error> {
    let mut out = invoke(root, "get", "")?;
    let session = out.stdout.starts_with("session:");
    if out.status == Some(3) {
        return Ok(Credential {
            session,
            ..Default::default()
        });
    }
    let bytes = STANDARD.decode(
        out.stdout
            .trim()
            .strip_prefix("session:")
            .unwrap_or(out.stdout.trim()),
    );
    out.stdout.zeroize();
    let record = Zeroizing::new(
        String::from_utf8(bytes.map_err(|_| unavailable())?).map_err(|_| unavailable())?,
    );
    parse(&record, session)
}

// 0.1.4 stored just the password. Neither field can contain a newline.
fn parse(record: &str, session: bool) -> Result<Credential, Error> {
    let (password, hint) = record.split_once('\n').unwrap_or((record, ""));
    if !valid(password) {
        return Err(unavailable());
    }
    let hint = crypto::checked_hint(password, hint).map_err(|_| unavailable())?;
    Ok(Credential {
        password: Some(Zeroizing::new(password.to_owned())),
        session,
        hint: hint.to_owned(),
    })
}

pub fn update(root: &str, password: Option<&str>, hint: &str) -> Result<(), Error> {
    let Some(password) = password else {
        invoke(root, "clear", "")?;
        return Ok(());
    };
    if !valid(password) {
        return Err(Error::Invalid("密码至少 6 位，最多 1024 字节。".into()));
    }
    let hint = crypto::checked_hint(password, hint).map_err(|e| Error::Invalid(e.into()))?;
    let mut record = Zeroizing::new(String::with_capacity(password.len() + 1 + hint.len()));
    record.push_str(password);
    if !hint.is_empty() {
        record.push('\n');
        record.push_str(hint);
    }
    invoke(root, "set", &record)?;
    Ok(())
}

fn unavailable() -> Error {
    Error::Failed(UNAVAILABLE.into())
}

// Run in plugin storage, never in the selected project. Keep credentials off argv.
fn invoke(root: &str, op: &str, password: &str) -> Result<openidea_plugin::ProcessOutput, Error> {
    let (program, args) = if root.as_bytes().get(1) == Some(&b':') || root.starts_with("//") {
        (
            "powershell.exe",
            vec![
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("credential.ps1"),
            ],
        )
    } else {
        ("python3", vec!["-I", "-c", include_str!("credential.py")])
    };
    let mut input = Zeroizing::new(String::with_capacity(1600));
    input.push_str(op);
    input.push('\n');
    STANDARD.encode_string(password, &mut input);
    input.push('\n');
    let args = args.into_iter().map(String::from).collect::<Vec<_>>();
    let out = host::run_process(program, &args, Some(&input)).map_err(|_| unavailable())?;
    if out.status == Some(0) || (op == "get" && out.status == Some(3)) {
        Ok(out)
    } else {
        Err(unavailable())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_existing_and_hinted_credentials() {
        let old = parse("old-key", false).unwrap();
        assert_eq!(old.password.unwrap().as_str(), "old-key");
        assert!(old.hint.is_empty());
        let new = parse("old-key\n第一所学校", true).unwrap();
        assert_eq!(new.password.unwrap().as_str(), "old-key");
        assert_eq!(new.hint, "第一所学校");
        assert!(parse("old-key\nOLD-KEY", false).is_err());
        assert!(parse("old-key\nx\ny", false).is_err());
    }
}
