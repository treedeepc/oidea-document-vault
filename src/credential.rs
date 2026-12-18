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
}

pub fn load(root: &str) -> Result<Credential, Error> {
    let mut out = invoke(root, "get", "")?;
    let session = out.stdout.starts_with("session:");
    if out.status == Some(3) {
        return Ok(Credential {
            password: None,
            session,
        });
    }
    let bytes = STANDARD.decode(
        out.stdout
            .trim()
            .strip_prefix("session:")
            .unwrap_or(out.stdout.trim()),
    );
    out.stdout.zeroize();
    let password = Zeroizing::new(
        String::from_utf8(bytes.map_err(|_| unavailable())?).map_err(|_| unavailable())?,
    );
    if !valid(&password) {
        return Err(unavailable());
    }
    Ok(Credential {
        password: Some(password),
        session,
    })
}

pub fn update(root: &str, password: Option<&str>) -> Result<(), Error> {
    if password.is_some_and(|s| !valid(s)) {
        return Err(Error::Invalid("密码至少 6 位，最多 1024 字节。".into()));
    }
    invoke(
        root,
        if password.is_some() { "set" } else { "clear" },
        password.unwrap_or_default(),
    )?;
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
    let mut input = Zeroizing::new(String::with_capacity(1400));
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
