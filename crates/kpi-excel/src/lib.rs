//! Excel import (calamine) and export (rust_xlsxwriter) for the KPI engine. No calculations here:
//! reading produces engine inputs, writing takes engine outputs.

mod read;
mod write;

pub use read::*;
pub use write::*;

use unicode_normalization::UnicodeNormalization;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("không mở được file Excel: {0}. File .xls cũ: mở bằng Excel và lưu lại dạng .xlsx rồi thử lại.")]
    Open(String),
    #[error("thiếu sheet '{0}'")]
    MissingSheet(String),
    #[error("{0}")]
    Layout(String),
    #[error("không ghi được file Excel: {0}")]
    Write(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Labels compare NFC, trimmed, lower-case, single-spaced (Excel text is often padded: "Ca ").
fn norm(s: &str) -> String {
    s.nfc()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
