# Authentication and security

TagCache includes built-in authentication with default credentials and flexible management options.

## Quick Start - Default Credentials
TagCache starts with well-known default credentials:
- **Username:** `admin`
- **Password:** `password`

**⚠️ Security Notice:** Change the default password immediately in production!

## Password Management CLI Commands

### Change Password
```bash
# Change the password (requires current credentials)
tagcache --username admin --password password change-password "your-new-secure-password"
```

### Reset to Defaults
```bash
# Master reset to default credentials (requires current credentials)
tagcache --username admin --password current-password reset-credentials
# After reset: username=admin, password=password
```

### Example Password Management Flow
```bash
# 1. Change from defaults
tagcache --username admin --password password change-password "MySecure123!"

# 2. Use new password for operations
tagcache --username admin --password "MySecure123!" stats

# 3. Reset if needed (emergency recovery)
tagcache --username admin --password "MySecure123!" reset-credentials
```

## What Is (and Is Not) Authenticated

| Interface | Authentication |
|-----------|----------------|
| HTTP API (port 8888) | Basic Auth or Bearer token. Only `/health` and the dashboard's static files are public |
| Redis-compatible port (6379) | `AUTH <password>` or `AUTH <username> <password>` |
| TagCache TCP protocol (port 1984) | **Off by default**: anyone who can reach the port can read, write and flush the cache. Set `security.tcp_require_auth = true` to require `AUTH` on every connection |

By default all three listeners bind to every network interface (`0.0.0.0`). If clients run on the same machine, set `server.bind_address = "127.0.0.1"` (or `BIND_ADDRESS=127.0.0.1`). Otherwise keep the TCP port on a private network or behind a firewall, and never expose it to the internet.

None of the listeners use TLS, so credentials and data travel unencrypted; put a TLS-terminating proxy in front for anything crossing an untrusted network. There is no login rate limiting either, so choose a long random password. The configuration file stores the password in plain text and is created readable by its owner only.

## Authentication for HTTP API

All API endpoints (except `/health`) require authentication using Basic Auth:

```bash
# Using current credentials
curl -u admin:password http://localhost:8888/stats

# Or with explicit Basic Auth header
echo -n "admin:password" | base64  # YWRtaW46cGFzc3dvcmQ=
curl -H "Authorization: Basic YWRtaW46cGFzc3dvcmQ=" http://localhost:8888/stats
```

## Advanced Authentication (Tokens & Rotation)

### Login for Token-Based Auth
```bash
# Get an auth token (alternative to Basic Auth)
curl -s -X POST http://localhost:8888/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"username":"admin","password":"password"}'
```
Response:
```json
{"token":"<48-char-random>","expires_in":3600}
```
`expires_in` is `authentication.token_lifetime_seconds`; after that the token is rejected and you log in again. Changing, rotating or resetting credentials invalidates every token.

### Using Tokens
```bash
# Use token instead of username/password
TOKEN="your-token-here"
curl -H "Authorization: Bearer $TOKEN" http://localhost:8888/stats
```

### Credential Rotation (Advanced)
```bash
# Rotate to new random credentials (invalidates all tokens, saved to the config file)
curl -X POST http://localhost:8888/auth/rotate \
  -H "Authorization: Bearer $TOKEN"
```
Response:
```json
{"ok":true,"username":"newRandomUser","password":"newRandomPass"}
```

## Security Best Practices

1. **Change Default Password:** Always change from `admin/password` in production
2. **Use HTTPS:** Put TagCache behind a TLS proxy (nginx, Caddy, Traefik)
3. **Network Security:** Bind to `127.0.0.1` when possible (`server.bind_address`). Firewall the ports, above all the unauthenticated TCP port 1984 (TagCache listens on all interfaces)
4. **Environment Variables:** Set `ALLOWED_ORIGIN` for CORS restrictions
5. **Regular Rotation:** Use the CLI or API to rotate credentials periodically

## Authentication Summary
- **Default:** `admin` / `password` (change immediately!)
- **CLI Management:** `change-password` and `reset-credentials` commands
- **API Access:** Basic Auth for all endpoints (except `/health`)
- **Redis port:** `AUTH` with the same credentials
- **TCP port 1984:** `AUTH` when `security.tcp_require_auth = true` (off by default)
- **Web Dashboard:** Integrated login with token management
- **Token-based:** Optional Bearer token authentication
- **Emergency Recovery:** Master reset command available

