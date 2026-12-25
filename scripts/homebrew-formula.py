#!/usr/bin/env python3
"""Fill the Homebrew formula with a release's version and checksums.

    homebrew-formula.py VERSION SHA256SUMS < packaging/homebrew/tagcache.rb > tagcache.rb

For every `url ".../NAME"` line followed by a `sha256 "..."` line, the checksum is replaced with
the one SHA256SUMS lists for NAME. Fails if a file the formula downloads is not in SHA256SUMS.
"""
import re
import sys


def fill(formula: str, version: str, sums: dict) -> str:
    formula, n = re.subn(r'(?m)^(\s*version ")[^"]*(")', rf"\g<1>{version}\g<2>", formula, count=1)
    assert n == 1, "formula has no version line"

    def checksum(match: re.Match) -> str:
        name = match.group(2)
        if name not in sums:
            sys.exit(f"{name} is not in SHA256SUMS")
        return f'{match.group(1)}{sums[name]}"'

    formula, n = re.subn(r'(url "[^"]*/([^"/]+)"\s*\n\s*sha256 ")[0-9a-f]*"', checksum, formula)
    assert n > 0, "formula has no url/sha256 pairs"
    return formula


def demo() -> None:
    before = 'version "1.0"\nurl "https://x/v#{version}/a.tar.gz"\n  sha256 "00"\n'
    after = fill(before, "2.0", {"a.tar.gz": "ab12"})
    assert 'version "2.0"' in after and 'sha256 "ab12"' in after, after


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        demo()
        sys.exit(print("ok"))
    version, sums_path = sys.argv[1:3]
    sums = {name.lstrip("*"): digest for digest, name in (line.split() for line in open(sums_path) if line.strip())}
    sys.stdout.write(fill(sys.stdin.read(), version, sums))
