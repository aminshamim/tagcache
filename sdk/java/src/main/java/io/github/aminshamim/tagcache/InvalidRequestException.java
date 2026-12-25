package io.github.aminshamim.tagcache;

/** The server refused the request, or the key was empty. {@link #getCode()} says why. */
public class InvalidRequestException extends TagCacheException {
    private static final long serialVersionUID = 1L;

    private final String code;

    /** @param code the reason, e.g. {@code key_too_long} */
    public InvalidRequestException(String code) {
        super(code, null);
        this.code = code;
    }

    /**
     * The server's reason, e.g. {@code key_too_long}, {@code value_too_large}, {@code too_many_tags},
     * {@code tag_too_long}, {@code out_of_memory}; {@code empty_key} when raised by this library.
     *
     * @return the reason
     */
    public String getCode() {
        return code;
    }
}
