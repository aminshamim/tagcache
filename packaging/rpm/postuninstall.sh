# Runs after the package's files are removed. The tagcache account and /var/lib/tagcache are
# left in place so settings and credentials survive a reinstall.
if [ -d /run/systemd/system ]; then
    systemctl daemon-reload >/dev/null 2>&1 || :
fi
exit 0
