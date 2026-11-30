use std::fmt;
use std::io;

#[derive(Debug)]
pub enum OpenerError {
    NonHttpUrl,
    Io(io::Error),
}

impl fmt::Display for OpenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenerError::NonHttpUrl => write!(f, "url must be http(s)"),
            OpenerError::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for OpenerError {}

fn opener_url(url: &str) -> Result<&str, OpenerError> {
    let parsed = url::Url::parse(url).map_err(|_| OpenerError::NonHttpUrl)?;
    if matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some() {
        Ok(url)
    } else {
        Err(OpenerError::NonHttpUrl)
    }
}

pub fn open_external(url: &str) -> Result<(), OpenerError> {
    let url = opener_url(url)?;
    open::that(url).map_err(OpenerError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opener_rejects_non_http() {
        assert!(matches!(
            opener_url("mailto:x@y"),
            Err(OpenerError::NonHttpUrl)
        ));
        assert!(matches!(
            opener_url("file:///etc/passwd"),
            Err(OpenerError::NonHttpUrl)
        ));
        assert!(matches!(
            opener_url("javascript:alert(1)"),
            Err(OpenerError::NonHttpUrl)
        ));
        assert!(opener_url("https://example.com").is_ok());
        assert!(opener_url("http://example.com").is_ok());
    }
}
