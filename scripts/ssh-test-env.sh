#!/bin/sh
# Starts a throwaway sshd on 127.0.0.1:2222 for the SSH integration tests and
# prints the environment to run them with:
#
#   eval "$(scripts/ssh-test-env.sh start)"
#   cargo test --test remote_hub_test --test remote_source_test
#   scripts/ssh-test-env.sh stop
#
# Needs /usr/sbin/sshd and /usr/libexec/sftp-server (macOS has both). The
# server accepts the keys it generates (`userkey`, and `userkey_pp` with the
# passphrase `secretpass`), allows TCP forwarding (for Jump Servers), and
# has no password login (it has no PAM).
#
# For the Device Shell tests (log_core's `device_shell_sshd`):
# - `key_<shell>` signs in as if <shell> were the login shell (sh, bash, zsh,
#   dash, csh, tcsh, fish: those installed; the others are named on stderr),
#   and `key_nologin` is refused as an account with no login is. The user's
#   account and home are not touched: their HOME is $DIR/home.
# - a second sshd on SSH_TEST_NO_SFTP_PORT (the port + 1) has no SFTP.
set -e
DIR="${SSH_TEST_DIR:-${TMPDIR:-/tmp}/log_gpui_sshd}"
PORT="${SSH_TEST_PORT:-2222}"
NO_SFTP_PORT="${SSH_TEST_NO_SFTP_PORT:-$((PORT + 1))}"
case "$1" in
start)
  rm -rf "$DIR"; mkdir -p "$DIR"
  ssh-keygen -q -t ed25519 -N "" -f "$DIR/hostkey"
  ssh-keygen -q -t ed25519 -N "secretpass" -f "$DIR/userkey_pp"
  ssh-keygen -q -t ed25519 -N "" -f "$DIR/userkey"
  cat "$DIR/userkey.pub" "$DIR/userkey_pp.pub" > "$DIR/authorized_keys"
  # A key per login shell: its forced command hands what was asked to that shell.
  mkdir -p "$DIR/home"
  # An empty one: zsh asks a new user questions without it.
  : > "$DIR/home/.zshrc"
  cat > "$DIR/as-shell" <<'SH'
#!/bin/sh
# as-shell <home> <shell>: what sshd does for a user whose login shell is <shell>.
HOME=$1 SHELL=$2
export HOME SHELL
cd "$HOME"
[ -n "$SSH_ORIGINAL_COMMAND" ] && exec "$SHELL" -c "$SSH_ORIGINAL_COMMAND"
exec "$SHELL" -l
SH
  cat > "$DIR/nologin" <<'SH'
#!/bin/sh
echo "This account is currently not available."
exit 1
SH
  chmod +x "$DIR/as-shell" "$DIR/nologin"
  for NAME in sh bash zsh dash csh tcsh fish nologin; do
    case "$NAME" in
    nologin) SHELL_PATH="$DIR/nologin" ;;
    *) SHELL_PATH="$(command -v "$NAME" || true)" ;;
    esac
    if [ -z "$SHELL_PATH" ]; then
      echo "not installed, its tests are skipped: $NAME" >&2
      continue
    fi
    ssh-keygen -q -t ed25519 -N "" -f "$DIR/key_$NAME"
    echo "command=\"$DIR/as-shell $DIR/home $SHELL_PATH\" $(cat "$DIR/key_$NAME.pub")" >> "$DIR/authorized_keys"
  done
  chmod 600 "$DIR/authorized_keys"
  # Stand-ins for docker, journalctl and kubectl (Remote Command tests): first
  # on the PATH of every command, reading their "logs" from $DIR/fake.
  HERE="$(cd "$(dirname "$0")" && pwd)"
  mkdir -p "$DIR/fakebin" "$DIR/fake"
  cp "$HERE"/fake-bin/* "$DIR/fakebin/"
  chmod +x "$DIR"/fakebin/*
  cat > "$DIR/sshd_config" <<CONF
Port $PORT
ListenAddress 127.0.0.1
HostKey $DIR/hostkey
PidFile $DIR/sshd.pid
AuthorizedKeysFile $DIR/authorized_keys
PasswordAuthentication no
KbdInteractiveAuthentication no
PubkeyAuthentication yes
UsePAM no
StrictModes no
AllowTcpForwarding yes
SetEnv PATH=$DIR/fakebin:/usr/bin:/bin:/usr/sbin:/sbin FAKE_DIR=$DIR/fake
Subsystem sftp /usr/libexec/sftp-server
LogLevel ERROR
CONF
  /usr/sbin/sshd -f "$DIR/sshd_config" -E "$DIR/sshd.log"
  sed -e '/^Subsystem /d' -e "s/^Port .*/Port $NO_SFTP_PORT/" -e "s|^PidFile .*|PidFile $DIR/sshd_no_sftp.pid|" \
    "$DIR/sshd_config" > "$DIR/sshd_config_no_sftp"
  /usr/sbin/sshd -f "$DIR/sshd_config_no_sftp" -E "$DIR/sshd_no_sftp.log"
  echo "export SSH_TEST_DIR=$DIR SSH_TEST_PORT=$PORT SSH_TEST_NO_SFTP_PORT=$NO_SFTP_PORT"
  ;;
stop)
  [ -f "$DIR/sshd_no_sftp.pid" ] && kill "$(cat "$DIR/sshd_no_sftp.pid")" || true
  [ -f "$DIR/sshd.pid" ] && kill "$(cat "$DIR/sshd.pid")" && rm -rf "$DIR"
  ;;
*)
  echo "usage: $0 start|stop" >&2; exit 1 ;;
esac
