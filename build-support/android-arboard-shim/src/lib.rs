use std::fmt;

#[derive(Debug, Clone, Copy)]
pub struct Error;

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("clipboard is unavailable on Android")
    }
}

impl std::error::Error for Error {}

pub struct Clipboard;

impl Clipboard {
    pub fn new() -> Result<Self, Error> {
        Err(Error)
    }

    pub fn set_text<T: Into<String>>(&mut self, _text: T) -> Result<(), Error> {
        Err(Error)
    }
}