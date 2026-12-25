/// Everything the client throws. A missing key is never an error.
public enum TagCacheError: Error, Equatable, Sendable {
    /// The server rejected the credentials (HTTP 401).
    case unauthorized
    /// The server refused the request. `code` is its reason, e.g. `key_too_long`.
    case invalidRequest(code: String)
    /// The server answered with an unexpected HTTP status.
    case server(status: Int, body: String)
    /// Could not reach the server, the request timed out, or the reply was not valid JSON.
    case connection(String)
}
