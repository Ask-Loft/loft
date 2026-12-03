#!/bin/sh
# Writes a release's entry in CHANGELOG.md from the change files under changes/, every Markdown
# file there but README.md, and removes the files it used. The entry, `## X.Y.Z (YYYY-MM-DD)`,
# stands above every entry the changelog holds, with one heading for each kind a file names, in
# the order Breaking, Security, Added, Changed, Fixed; each file is one bullet that opens with its
# lead in bold, in the order of the files' names. The date is the one given, or today's in UTC.
# It refuses, changing nothing, where changes/ holds no change file, where a file names no known
# kind, and where the changelog already holds an entry for the version. Run at release step 1.
#   scripts/changelog.sh 3.0.0 [2026-12-10]
set -eu
fail() {
  echo "changelog: $*" >&2
  exit 1
}
[ $# -ge 1 ] && [ $# -le 2 ] || {
  echo "usage: scripts/changelog.sh X.Y.Z [YYYY-MM-DD]" >&2
  exit 2
}
version=$1
date=${2:-$(date -u +%Y-%m-%d)}
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
echo "$date" | grep -Eq '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' || fail "the date $date is not YYYY-MM-DD"
if grep -Fq "## $version (" CHANGELOG.md; then
  fail "CHANGELOG.md already holds an entry for $version"
fi
files=$(find changes -maxdepth 1 -type f -name '*.md' ! -name README.md | LC_ALL=C sort)
[ -n "$files" ] || fail "changes/ holds no change file"

# The kind the front matter of the file $1 names, or nothing.
kind_of() {
  awk 'NR == 1 && $0 != "---" { exit }
    NR > 1 && $0 == "---" { exit }
    NR > 1 && /^kind:/ { sub(/^kind:[ \t]*/, ""); sub(/[ \t]+$/, ""); print; exit }' "$1"
}

for file in $files; do
  case $(kind_of "$file") in
  breaking | security | added | changed | fixed) ;;
  *) fail "$file names no kind of breaking, security, added, changed and fixed" ;;
  esac
done

# The file $1 as one bullet: its lead in bold, the paragraph after it on the same bullet, and
# each later paragraph, such as a migration note, indented beneath it.
bullet() {
  awk 'BEGIN { p = 0 }
    NR == 1 { front = 1; next }
    front && $0 == "---" { front = 0; next }
    front { next }
    /^[ \t]*$/ { if (n[p] > 0) p++; next }
    { n[p]++; line[p, n[p]] = $0 }
    END {
      if (n[p] == 0) p--
      for (i = 1; i <= n[0]; i++) {
        text = (i == 1 ? "- **" : "  ") line[0, i]
        if (i == n[0]) {
          text = text "**"
          if (p >= 1) text = text " " line[1, 1]
        }
        print text
      }
      for (i = 2; i <= n[1]; i++) print "  " line[1, i]
      for (q = 2; q <= p; q++) {
        print ""
        for (i = 1; i <= n[q]; i++) print "  " line[q, i]
      }
    }' "$1"
}

entry=$(mktemp)
written=$(mktemp)
trap 'rm -f "$entry" "$written"' EXIT
printf '## %s (%s)\n' "$version" "$date" >"$entry"
for kind in breaking security added changed fixed; do
  heading=
  for file in $files; do
    [ "$(kind_of "$file")" = "$kind" ] || continue
    if [ -z "$heading" ]; then
      heading=$(echo "$kind" | awk '{ print toupper(substr($0, 1, 1)) substr($0, 2) }')
      printf '\n### %s\n\n' "$heading" >>"$entry"
    fi
    bullet "$file" >>"$entry"
  done
done

awk -v entry="$entry" '
  function put() { while ((getline text < entry) > 0) print text; print ""; done = 1 }
  !done && /^## / { put() }
  { print }
  END { if (!done) { print ""; put() } }' CHANGELOG.md >"$written"
cat "$written" >CHANGELOG.md
for file in $files; do
  rm "$file"
done
echo "changelog: wrote $version ($date) from $(echo "$files" | wc -l | tr -d ' ') change files" >&2
