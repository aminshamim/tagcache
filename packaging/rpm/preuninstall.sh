# Runs before the package's files are removed. $1 is 0 on a real removal, 1 on an upgrade.
if [ "$1" -eq 0 ] && [ -d /run/systemd/system ]; then
    systemctl stop tagcache >/dev/null 2>&1 || :
    systemctl disable tagcache >/dev/null 2>&1 || :
fi
exit 0
