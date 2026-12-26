#!/bin/sh
# Starts Sansqrit Chip on Linux and macOS: builds it when needed and opens it in the browser.
#   sh start.sh         start
#   sh start.sh icon    add an icon to the applications menu (Linux) or to ~/Applications (macOS)
# Anything else is passed on, for example: sh start.sh --port 9000
root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 1
exe="$root/target/release/sansqrit-chip"

if [ "$1" = icon ]; then
  if [ "$(uname -s)" = Darwin ]; then
    app="$HOME/Applications/Sansqrit Chip.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" || exit 1
    cp "$root/assets/icon.icns" "$app/Contents/Resources/icon.icns" || exit 1
    cat > "$app/Contents/Info.plist" <<'END'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Sansqrit Chip</string>
<key>CFBundleIdentifier</key><string>com.sansqrit.chip.starter</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleExecutable</key><string>start</string>
<key>CFBundleIconFile</key><string>icon</string>
</dict></plist>
END
    quoted=$(printf '%s' "$root/start.command" | sed "s/'/'\\\\''/g")
    printf "#!/bin/sh\nexec open -a Terminal '%s'\n" "$quoted" > "$app/Contents/MacOS/start" || exit 1
    chmod +x "$app/Contents/MacOS/start" "$root/start.command" "$root/start.sh"
  else
    menu="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
    app="$menu/sansqrit-chip.desktop"
    mkdir -p "$menu" || exit 1
    # inside the quotes of an Exec line these characters need two backslashes, and a percent sign is written twice
    quoted=$(printf '%s' "$root/start.sh" | sed 's/[\\"`$]/\\\\&/g; s/%/%%/g')
    printf '[Desktop Entry]\nType=Application\nName=Sansqrit Chip\nComment=Design and emulate quantum chips\nExec=sh "%s"\nIcon=%s\nTerminal=true\nCategories=Science;Engineering;\n' "$quoted" "$root/assets/icon.png" > "$app" || exit 1
  fi
  echo "Added: $app"
  exit 0
fi

command -v cargo >/dev/null 2>&1 || PATH="$HOME/.cargo/bin:$PATH"
if command -v cargo >/dev/null 2>&1; then
  [ -x "$exe" ] || echo "Building Sansqrit Chip. The first time takes a few minutes."
  if ! (cd "$root" && cargo build --release --quiet -p chip-cli); then
    [ -x "$exe" ] || { echo "The build failed. The messages above say why. A C compiler is needed too (macOS: xcode-select --install)."; exit 1; }
    echo "The build failed, so the version built earlier is started."
  fi
elif [ ! -x "$exe" ]; then
  echo "Rust is needed to build this program. Install it from https://rustup.rs and run this file again."
  exit 1
fi
exec "$exe" serve --open --data "$root/projects" "$@"
