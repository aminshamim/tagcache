package io.github.aminshamim.tagcache;

/** The server answered with an unexpected HTTP status. */
public class ServerException extends TagCacheException {
    private static final long serialVersionUID = 1L;

    private final int status;

    /**
     * @param status the HTTP status code
     * @param body the response body, used in the message
     */
    public ServerException(int status, String body) {
        super(body.isEmpty() ? "HTTP " + status : "HTTP " + status + ": " + body.substring(0, Math.min(200, body.length())), null);
        this.status = status;
    }

    /**
     * The HTTP status code.
     *
     * @return the status
     */
    public int getStatus() {
        return status;
    }
}
