package io.github.aminshamim.tagcache;

/** Could not reach the server, the request timed out, or the reply was not the expected JSON. */
public class ConnectionException extends TagCacheException {
    private static final long serialVersionUID = 1L;

    /**
     * @param message what went wrong
     * @param cause the underlying failure, or null
     */
    public ConnectionException(String message, Throwable cause) {
        super(message, cause);
    }
}
