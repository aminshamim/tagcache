"""The error raised by the TagCache client. A missing key is never an error."""


struct TagCacheError(Copyable, Writable):
    """What went wrong. Prints as `<kind>: <message>`.

    `kind` is one of:

    - `"Unauthorized"`: the server rejected the credentials (HTTP 401).
    - `"InvalidRequest"`: the server refused the request; `message` is its reason
      code, e.g. `key_too_long`. Also raised for an empty key or a bad `mode`.
    - `"Server"`: any other HTTP error; `status` holds the status code.
    - `"Connection"`: the server could not be reached, timed out, or sent a
      reply that could not be understood.
    """

    var kind: String
    var message: String
    var status: Int  # HTTP status for kind "Server", otherwise 0

    def __init__(out self, kind: String, message: String, status: Int = 0):
        self.kind = kind
        self.message = message
        self.status = status

    @implicit
    def __init__(out self, error: Error):
        """A failure while reading a reply through Python: the reply was not what was expected."""
        self.kind = "Connection"
        self.message = String(error)
        self.status = 0

    def write_to(self, mut writer: Some[Writer]):
        writer.write(self.kind, ": ", self.message)
