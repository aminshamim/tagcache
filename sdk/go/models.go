package tagcache

// Entry is a stored key with its metadata.
type Entry struct {
	Key string `json:"key"`
	// Value is empty in Search results, which never carry values.
	Value string   `json:"value,omitempty"`
	Tags  []string `json:"tags"`
	// TTLMs is the time remaining in milliseconds; nil means the key never
	// expires. As a duration: time.Duration(*e.TTLMs) * time.Millisecond.
	TTLMs *int64 `json:"ttl_ms"`
	// CreatedMs is the creation time as Unix milliseconds (see time.UnixMilli);
	// 0 when the server did not report it.
	CreatedMs int64 `json:"created_ms"`
}

// Stats holds the server's counters. Fields an older server does not report
// stay at zero; fields this struct does not know are ignored.
type Stats struct {
	Hits           int64   `json:"hits"`
	Misses         int64   `json:"misses"`
	Puts           int64   `json:"puts"`
	Invalidations  int64   `json:"invalidations"`
	Items          int64   `json:"items"`
	Bytes          int64   `json:"bytes"`
	Tags           int64   `json:"tags"`
	Evictions      int64   `json:"evictions"`
	UsedMemory     int64   `json:"used_memory"`
	MaxMemory      int64   `json:"max_memory"`
	HitRatio       float64 `json:"hit_ratio"`
	EvictionPolicy string  `json:"eviction_policy"`
}

// Mode selects which keys InvalidateTags removes.
type Mode string

const (
	ModeAny Mode = "any" // keys carrying at least one of the tags
	ModeAll Mode = "all" // keys carrying every tag
)

// Search is the query for Client.Search. Zero-valued fields are left out;
// the filters that are set must all match.
type Search struct {
	TagAny  []string // keys carrying at least one of these tags
	TagAll  []string // keys carrying every one of these tags
	Prefix  string   // keys starting with this
	Pattern string   // keys matching this glob, e.g. "user:*"
	Limit   int      // at most this many results; 0 = server default
}
