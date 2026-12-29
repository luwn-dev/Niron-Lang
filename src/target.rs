//! Target and optimization choices shared by both code generators.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Windows,
    Linux,
}

impl Target {
    pub fn host() -> Result<Self, String> {
        match (std::env::consts::ARCH, std::env::consts::OS) {
            ("x86_64", "windows") => Ok(Self::Windows),
            ("x86_64", "linux") => Ok(Self::Linux),
            _ => Err("the host target is unsupported; choose --target explicitly".into()),
        }
    }

    pub fn executable(self) -> &'static str {
        match self {
            Self::Windows => "exe",
            Self::Linux => "out",
        }
    }
}

#[derive(Clone, Copy, Default)]
pub enum Optimization {
    #[default]
    None,
    Speed,
    Size,
}
