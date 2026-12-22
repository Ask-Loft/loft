#!/bin/sh
# The archives of the GitHub release: the `loft` built for each platform,
# `<binaries>/<platform>-<arch>/loft` (`loft.exe` on Windows), with LICENSE and NOTICE beside it.
# An archive is known by the SHA-256 it had when it was packed, one line for each archive as
# `shasum` prints it. Keep these digests apart from the archives, so that whatever changes an
# archive cannot change its digest too.
#   scripts/release-archives.sh pack <binaries> <out> <version>
#     Packs `<out>/loft-<version>-<platform>-<arch>.tar.gz` (`.zip` for Windows), inspects each and
#     prints the digests. It leaves no archive where one fails.
#   scripts/release-archives.sh inspect <binaries> <archives> <digests>
#     Fails unless the archives have these digests and each holds exactly the files packed into it.
#     It reads an archive only once its digest matches, and no further than those files' size: a
#     small archive can unpack to any size.
#   scripts/release-archives.sh check <archives> <digests>
#     Fails unless the directory holds exactly the archives with these digests. It unpacks nothing.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
platforms="darwin-arm64 darwin-x64 linux-arm64 linux-x64 win32-arm64 win32-x64"
# macOS's tar would add a file of its own beside each file that has extended attributes.
export COPYFILE_DISABLE=1

fail() {
  echo "release-archives: $1" >&2
  exit 1
}

executable() {
  case "$1" in
    win32-*) echo loft.exe ;;
    *) echo loft ;;
  esac
}

size() {
  echo $(($(wc -c <"$1")))
}

# Fails unless the files in the directory $1 have exactly the digests $2.
check() {
  found=$(cd "$1" && shasum -a 256 -- *) || fail "the archives in $1 cannot be read"
  [ "$found" = "$2" ] || fail "the archives in $1 are not the ones packed"
}

# Everything the archive $1 unpacks to.
unpacked() {
  case "$1" in
    *.zip) unzip -p "$1" ;;
    *) gzip -dc "$1" ;;
  esac
}

# The names in the archive $1, which it must be sound to its end to give.
names() {
  case "$1" in
    *.zip) unzip -tqq "$1" >&2 && unzip -Z1 "$1" ;;
    *) tar -tzf "$1" ;;
  esac
}

# The file $2 of the archive $1.
member() {
  case "$1" in
    *.zip) unzip -p "$1" "$2" ;;
    *) tar -xzOf "$1" "$2" ;;
  esac
}

inspect() {
  # What is compared and read is one copy that nothing else writes.
  copy="$stage/inspected"
  mkdir "$copy"
  cp "$2"/* "$copy/"
  check "$copy" "$3"
  for archive in "$copy"/*; do
    name=${archive##*/}
    platform=$(echo "$name" | sed -E 's/^.*-([a-z0-9]+-[a-z0-9]+)\.(tar\.gz|zip)$/\1/')
    executable=$(executable "$platform")
    binary="$1/$platform/$executable"
    [ -f "$binary" ] || fail "$name is of no platform with a binary"
    # A tar archive also holds a header for each file, and padding.
    limit=$(($(size "$binary") + $(size "$root/LICENSE") + $(size "$root/NOTICE") + 65536))
    read=$(($(unpacked "$archive" | head -c $((limit + 1)) | wc -c)))
    [ "$read" -le "$limit" ] || fail "$name unpacks to more than the files packed into it"
    held=$(names "$archive") || fail "$name cannot be read"
    [ "$held" = "$executable
LICENSE
NOTICE" ] || fail "$name does not hold exactly $executable, LICENSE and NOTICE"
    for file in "$binary" "$root/LICENSE" "$root/NOTICE"; do
      member "$archive" "${file##*/}" | cmp -s - "$file" ||
        fail "$name holds another ${file##*/} than the one packed"
    done
  done
}

pack() {
  mkdir -p "$2"
  [ -z "$(ls -A "$2")" ] || fail "$2 already holds files"
  for notice in LICENSE NOTICE; do
    [ -s "$root/$notice" ] || fail "no text in $root/$notice"
  done
  mkdir "$stage/packed"
  digests=
  for platform in $platforms; do
    executable=$(executable "$platform")
    binary="$1/$platform/$executable"
    [ -s "$binary" ] || fail "no binary at $binary"
    dir="$stage/$platform"
    mkdir "$dir"
    cp "$binary" "$root/LICENSE" "$root/NOTICE" "$dir/"
    chmod 644 "$dir/LICENSE" "$dir/NOTICE"
    chmod 755 "$dir/$executable"
    name="loft-$3-$platform"
    case "$platform" in
      win32-*)
        name="$name.zip"
        (cd "$dir" && zip -qX "$stage/packed/$name" "$executable" LICENSE NOTICE)
        ;;
      *)
        name="$name.tar.gz"
        tar -czf "$stage/packed/$name" -C "$dir" "$executable" LICENSE NOTICE
        ;;
    esac
    digest=$(cd "$stage/packed" && shasum -a 256 -- "$name")
    digests="${digests:+$digests
}$digest"
  done
  inspect "$1" "$stage/packed" "$digests"
  mv "$stage/packed"/* "$2/"
  check "$2" "$digests"
  echo "$digests"
}

case "${1-} $#" in
  "pack 4") pack "$2" "$3" "$4" ;;
  "inspect 4") inspect "$2" "$3" "$4" ;;
  "check 3") check "$2" "$3" ;;
  *)
    sed -n 's/^#   scripts/usage: scripts/p' "$0" >&2
    exit 2
    ;;
esac
