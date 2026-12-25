package io.github.aminshamim.tagcache;

/** The server rejected the credentials (HTTP 401). */
public class UnauthorizedException extends TagCacheException {
    private static final long serialVersionUID = 1L;

    /** Creates the exception. */
    public UnauthorizedException() {
        super("the server rejected the credentials", null);
    }
}
