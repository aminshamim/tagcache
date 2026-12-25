package io.github.aminshamim.tagcache;

/** Which keys {@link TagCache#invalidateTags} removes. */
public enum TagMatch {
    /** Keys carrying at least one of the tags. */
    ANY,
    /** Keys carrying every one of the tags. */
    ALL
}
