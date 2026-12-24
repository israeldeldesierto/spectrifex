#!/usr/bin/env bash
# Builds the FFmpeg that a video player needs, for Windows x86-64, from Linux with
# MinGW: every decoder and demuxer of FFmpeg's own, dav1d for AV1, the filters of
# the playback speed, and nothing that writes, records or goes to the network.
# Usage: tools/build_ffmpeg.sh <output folder>
set -euo pipefail

# The commit of the build in tools/ffmpeg.lock, so the bindings stay right.
ffmpeg_commit=27b8d1a017de62b51c0f3a039327b5cc2d7ea13f
dav1d_tag=1.5.1
host=x86_64-w64-mingw32

out=$(realpath -m "$1")
work=$(mktemp -d)
deps=$work/deps

git clone --quiet --depth 1 --branch "$dav1d_tag" https://code.videolan.org/videolan/dav1d.git "$work/dav1d"
cat > "$work/mingw.meson" <<CROSS
[binaries]
c = '$host-gcc'
ar = '$host-ar'
strip = '$host-strip'
windres = '$host-windres'
[host_machine]
system = 'windows'
cpu_family = 'x86_64'
cpu = 'x86_64'
endian = 'little'
CROSS
meson setup "$work/dav1d/build" "$work/dav1d" --cross-file "$work/mingw.meson" \
    --default-library=static --buildtype=release --prefix="$deps" --libdir=lib \
    -Denable_tools=false -Denable_tests=false
ninja -C "$work/dav1d/build" install

git init --quiet "$work/ffmpeg"
git -C "$work/ffmpeg" fetch --quiet --depth 1 https://github.com/FFmpeg/FFmpeg.git "$ffmpeg_commit"
git -C "$work/ffmpeg" checkout --quiet FETCH_HEAD
cd "$work/ffmpeg"
# ffprobe is not packaged: it lists what the build can read.
PKG_CONFIG_LIBDIR="$deps/lib/pkgconfig" ./configure \
    --prefix="$out" --arch=x86_64 --target-os=mingw32 --cross-prefix="$host-" \
    --pkg-config=pkg-config --pkg-config-flags=--static \
    --extra-ldflags='-static -static-libgcc' \
    --enable-shared --disable-static --enable-version3 --disable-debug --disable-doc \
    --disable-autodetect --enable-zlib --enable-libdav1d --enable-d3d11va --enable-dxva2 \
    --enable-w32threads --disable-pthreads \
    --disable-network --disable-ffmpeg --disable-ffplay --enable-ffprobe \
    --disable-avdevice --disable-swscale \
    --disable-encoders --disable-muxers --disable-devices \
    --disable-filters --enable-filter=abuffer,abuffersink,aformat,anull,aresample,atempo
make -j"$(nproc)"
make install
cp COPYING.LGPLv3 "$out/LICENSE.txt"

# The program ships these DLLs and no other: none may ask for a MinGW one.
for dll in "$out"/bin/*.dll; do
    echo "== $(basename "$dll")"
    "$host-objdump" -p "$dll" | grep 'DLL Name'
done
if "$host-objdump" -p "$out"/bin/*.dll | grep -Ei 'DLL Name: (libgcc|libwinpthread|libdav1d|zlib)'; then
    echo 'a DLL depends on one that would not be shipped' >&2
    exit 1
fi
ls -l "$out/bin" "$out/lib"
