#!/bin/sh
# Installs the newest `muni` for Linux or macOS into ~/.local/bin, or into $MUNI_BIN.
set -eu
from=${MUNI_FROM:-https://github.com/muniworld/muni-cli/releases/latest/download}
bin=${MUNI_BIN:-$HOME/.local/bin}

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) target=x86_64-unknown-linux-musl ;;
  Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-musl ;;
  Darwin-arm64) target=aarch64-apple-darwin ;;
  Darwin-x86_64) target=x86_64-apple-darwin ;;
  *) echo "There is no ready-made muni for $(uname -s) on $(uname -m). Build it with cargo instead." >&2; exit 1 ;;
esac
file=muni-$target.tar.gz

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
curl -fsSL "$from/$file" -o "$dir/$file"
curl -fsSL "$from/SHA256SUMS" -o "$dir/SHA256SUMS"

wanted=$(grep " $file\$" "$dir/SHA256SUMS" | cut -d' ' -f1)
if command -v sha256sum > /dev/null; then found=$(sha256sum "$dir/$file"); else found=$(shasum -a 256 "$dir/$file"); fi
if [ -z "$wanted" ] || [ "${found%% *}" != "$wanted" ]; then
  echo "The download is damaged, so nothing was installed." >&2
  exit 1
fi

tar xzf "$dir/$file" -C "$dir"
mkdir -p "$bin"
mv "$dir/muni/muni" "$bin/muni"
echo "Installed $("$bin/muni" --version) in $bin"
case ":$PATH:" in *":$bin:"*) ;; *) echo "Add $bin to your PATH to use it." ;; esac
