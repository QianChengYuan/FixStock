use thiserror::Error;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Message(String),
    #[error("数据库错误: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("连接池错误: {0}")]
    Pool(#[from] r2d2::Error),
    #[error("权限不足: {0}")]
    Forbidden(String),
    #[error("参数错误: {0}")]
    Invalid(String),
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),
}

impl AppError {
    pub fn msg<S: Into<String>>(s: S) -> Self {
        Self::Message(s.into())
    }
    pub fn invalid<S: Into<String>>(s: S) -> Self {
        Self::Invalid(s.into())
    }
    pub fn forbidden<S: Into<String>>(s: S) -> Self {
        Self::Forbidden(s.into())
    }
}

pub fn ensure(cond: bool, msg: &str) -> Result<()> {
    if cond {
        Ok(())
    } else {
        Err(AppError::msg(msg))
    }
}
