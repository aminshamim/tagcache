package io.github.aminshamim.tagcache;

/** Base class for every error this library raises. A missing key is never an error. */
public class TagCacheException extends RuntimeException {
    private static final long serialVersionUID = 1L;

    /**
     * @param message what went wrong
     * @param cause the underlying failure, or null
     */
    public TagCacheException(String message, Throwable cause) {
        super(message, cause);
    }
}
