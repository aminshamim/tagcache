//! Errors returned by the client. A missing key is never an error.

/// Everything that can go wrong when talking to TagCache.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The server rejected the credentials (HTTP 401).
    #[error("the server rejected the credentials")]
    Unauthorized,

    /// The server refused the request (HTTP 400, or `{"ok": false}`), or the
    /// arguments were rejected before sending (`empty_key`, `invalid_url`).
    #[error("invalid request: {code}")]
    InvalidRequest {
        /// The server's reason, e.g. `key_too_long` or `value_too_large`.
        code: String,
    },

    /// The server answered with an unexpected HTTP status.
    #[error("HTTP {status}: {body:.200}")]
    Server {
        /// The HTTP status code.
        status: u16,
        /// The response body, as text.
        body: String,
    },

    /// Could not reach the server, the request timed out, or the reply was not the expected JSON.
    #[error("{0}")]
    Connection(String),
}
