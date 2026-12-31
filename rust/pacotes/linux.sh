#!/bin/bash
# Gera o .deb e o AppImage a partir do executável pronto (com --features portatil).
# Uso: rust/pacotes/linux.sh EXECUTÁVEL VERSÃO PASTA_DE_SAÍDA
set -euo pipefail
APP=$(realpath "$1") VERSION=$2
mkdir -p "$3"
OUT=$(realpath "$3") HERE=$(realpath "$(dirname "$0")")
ID=analise-de-partidas
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# arquivos em comum
ROOT=$WORK/root
install -Dm755 "$APP" "$ROOT/usr/bin/$ID"
install -Dm644 "$HERE/../assets/icon.png" "$ROOT/usr/share/icons/hicolor/512x512/apps/$ID.png"
install -Dm644 "$HERE/$ID.desktop" "$ROOT/usr/share/applications/$ID.desktop"

# .deb
cp -r "$ROOT" "$WORK/deb"
install -Dm644 "$HERE/../../LICENSE" "$WORK/deb/usr/share/doc/$ID/copyright"
mkdir "$WORK/deb/DEBIAN"
cat > "$WORK/deb/DEBIAN/control" <<EOF
Package: $ID
Version: $VERSION
Architecture: amd64
Maintainer: Rafael Felipe da Silva <48489919+RafaelFelps@users.noreply.github.com>
Installed-Size: $(du -sk "$ROOT" | cut -f1)
Depends: libwebkit2gtk-4.1-0, libxdo3
Section: games
Priority: optional
Homepage: https://github.com/RafaelFelps/ChessAnalysis
Description: Análise de partidas de xadrez com Stockfish
EOF
dpkg-deb --root-owner-group --build "$WORK/deb" "$OUT/AnaliseDePartidas-Linux-$VERSION.deb"

# AppImage: leva o WebKitGTK e o GTK junto
cd "$WORK"
export APPIMAGE_EXTRACT_AND_RUN=1 DEPLOY_GTK_VERSION=3 NO_STRIP=1
curl -fsSLO https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
curl -fsSLO https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh
curl -fsSLO https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
chmod +x linuxdeploy*
chmod +x appimagetool*
cp -r "$ROOT" AppDir
./linuxdeploy-x86_64.AppImage --appdir AppDir --plugin gtk --desktop-file "AppDir/usr/share/applications/$ID.desktop"
# O WebKit abre os processos dele por um caminho fixo em /usr. Trocado por um relativo, vale a pasta de onde o AppRun abre o app.
WEBKIT=/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1
mkdir -p "AppDir$WEBKIT"
cp -r $WEBKIT/. "AppDir$WEBKIT/"
find AppDir/usr/lib \( -name 'libwebkit2gtk*' -o -name 'libjavascriptcoregtk*' -o -name 'libwebkit2gtkinjectedbundle*' \) -type f -exec sed -i 's|/usr/lib|././/lib|g' {} +
rm -f AppDir/AppRun
cat > AppDir/AppRun <<'EOF'
#!/bin/bash
export APPDIR=${APPDIR:-$(dirname "$(readlink -f "$0")")}
for hook in "$APPDIR"/apprun-hooks/*.sh; do . "$hook"; done
export LD_LIBRARY_PATH="$APPDIR/usr/lib:$APPDIR/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
cd "$APPDIR/usr"
exec "$APPDIR/usr/bin/analise-de-partidas" "$@"
EOF
chmod +x AppDir/AppRun
ARCH=x86_64 ./appimagetool-x86_64.AppImage AppDir "$OUT/AnaliseDePartidas-Linux-$VERSION.AppImage"
