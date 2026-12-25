# Runs after the package's files are installed (first install and upgrades).
# Creates the account and directories the systemd unit needs; same as packaging/debian/postinst.
getent group tagcache >/dev/null || groupadd --system tagcache
getent passwd tagcache >/dev/null || \
    useradd --system --gid tagcache --no-create-home --home-dir /var/lib/tagcache --shell /sbin/nologin tagcache
install -d -o tagcache -g tagcache -m 755 /var/lib/tagcache /var/log/tagcache
if [ -d /run/systemd/system ]; then
    systemctl daemon-reload >/dev/null 2>&1 || :
    # On an upgrade ($1 >= 2), restart the service if it is running
    [ "$1" -ge 2 ] && systemctl try-restart tagcache >/dev/null 2>&1 || :
fi
exit 0
