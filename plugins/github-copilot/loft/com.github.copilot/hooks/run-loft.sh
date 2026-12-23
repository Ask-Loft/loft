#!/bin/sh
# Runs `loft yard hook --provider github-copilot` for the Copilot event named by the one argument, on
# the hook object on standard input, and hands on its reply, its messages and its exit code. Copilot
# blocks a tool call whose hook fails, so this decides nothing where no `loft` can be run, or where the one
# it finds is another program or too old to know the provider: the start tells the agent that Yard is
# unavailable, and every other event gets no reply. What a `loft` that knows the provider answers, a
# failure included, is never softened here.

# The `loft` on the search path, else the one `cargo install` puts in the bin of cargo's home, which an
# app that isn't started from a shell leaves off the path. A relative folder is passed over: it would
# lie in the project.
loft=
set -f
IFS=:
for dir in $PATH "${CARGO_HOME:-$HOME/.cargo}/bin"; do
  case $dir in
    /*) if [ -f "$dir/loft" ] && [ -x "$dir/loft" ]; then loft=$dir/loft && break; fi ;;
  esac
done
unset IFS

# Another program named `loft` must see nothing of the hook, so its version is asked for first, with no
# input. Loft's names the format it reads on a line of its own; the name `loft` alone tells nothing.
newline='
'
if [ -n "$loft" ] && { version=$("$loft" --version < /dev/null); } 2> /dev/null; then
  case $newline$version$newline in
    *"${newline}format loftspec/1$newline"*)
      "$loft" yard hook --provider github-copilot
      status=$?
      # 2 is `loft`'s code for arguments it doesn't know, and a shell's for a program that can't be run
      # are 126 and 127. The provider never exits with any of them.
      case $status in
        2 | 126 | 127) ;;
        *) exit "$status" ;;
      esac
      ;;
  esac
fi

# Copilot's pipe breaks where nobody reads it.
cat > /dev/null
if [ "$1" = SessionStart ]; then
  printf '%s\n' '{"additionalContext":"Yard is unavailable: the Loft plugin found no `loft` that serves GitHub Copilot. Run no `loft yard` command. If this project uses Loft, tell the person to install or update `loft`, to put it on the search path of the app that starts Copilot, and to start a new session. Otherwise go on without Yard."}'
fi
exit 0
