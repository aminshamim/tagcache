/** Errors thrown by the TagCache client. A missing key is never an error. */

/** Base class for every error this library throws. */
export class TagCacheError extends Error {
  constructor(message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = new.target.name;
  }
}

/** The server rejected the credentials (HTTP 401). */
export class UnauthorizedError extends TagCacheError {}

/** The server refused the request. `code` is its reason, e.g. `key_too_long`. */
export class InvalidRequestError extends TagCacheError {
  constructor(readonly code: string) {
    super(code);
  }
}

/** The server answered with an unexpected HTTP status. */
export class ServerError extends TagCacheError {
  constructor(readonly status: number, body = "") {
    super(body ? `HTTP ${status}: ${body.slice(0, 200)}` : `HTTP ${status}`);
  }
}

/** Could not reach the server, the request timed out, or the reply was not JSON. */
export class ConnectionError extends TagCacheError {}
