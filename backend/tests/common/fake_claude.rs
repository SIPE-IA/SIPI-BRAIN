use serde_json::json;
use std::path::PathBuf;

/// Stand-in for the Claude CLI: a script that records its arguments and input and prints `reply.json`.
#[derive(Clone)]
pub struct FakeClaude {
    pub dir: PathBuf,
    pub program: String,
}

impl FakeClaude {
    pub fn start() -> Self {
        let dir = std::env::temp_dir().join(format!("fake-claude-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        #[cfg(windows)]
        let (name, script) = (
            "claude.cmd",
            "@echo off\r\necho %* > \"%~dp0args.txt\"\r\nfindstr \"^\" > \"%~dp0input.txt\"\r\ntype \"%~dp0reply.json\"\r\n",
        );
        #[cfg(not(windows))]
        let (name, script) = (
            "claude",
            "#!/bin/sh\nd=$(dirname \"$0\")\necho \"$@\" > \"$d/args.txt\"\ncat > \"$d/input.txt\"\ncat \"$d/reply.json\"\n",
        );
        let program = dir.join(name);
        std::fs::write(&program, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let program = program.to_str().unwrap().to_owned();
        Self { dir, program }
    }

    pub fn prints(&self, result: &str, is_error: bool) {
        let reply = json!({"is_error": is_error, "result": result}).to_string();
        std::fs::write(self.dir.join("reply.json"), reply).unwrap();
    }

    /// Everything sent to the CLI by its latest call; empty if it was never called.
    pub fn received(&self) -> String {
        String::from_utf8_lossy(&std::fs::read(self.dir.join("input.txt")).unwrap_or_default())
            .into_owned()
    }
}
