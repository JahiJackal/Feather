#!/usr/bin/env bash
# Run in a dedicated build directory on Linux with mingw-w64 and nasm.
set -euo pipefail
ffmpeg=ffmpeg-8.1.4
zlib=zlib-1.3.2
fetch() {
    local sha=$1
    shift
    local file=${1##*/}
    if [[ ! -f "$file" ]]; then
        local ok=0
        for url in "$@"; do
            if curl --fail --location --retry 3 "$url" -o "$file" && echo "$sha  $file" | sha256sum -c -; then
                ok=1
                break
            fi
            rm -f "$file"
        done
        if [[ "$ok" -ne 1 ]]; then
            echo "Failed to fetch verified $file" >&2
            exit 1
        fi
    else
        echo "$sha  $file" | sha256sum -c -
    fi
    tar xf "$file"
}
fetch 8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac \
    "https://ffmpeg.org/releases/$ffmpeg.tar.xz"
fetch bb329a0a2cd0274d05519d61c667c062e06990d72e125ee2dfa8de64f0119d16 \
    "https://github.com/madler/zlib/releases/download/v${zlib#zlib-}/$zlib.tar.gz" \
    "https://zlib.net/fossils/$zlib.tar.gz"

cross=x86_64-w64-mingw32-
jobs=$(nproc)
make -C "$zlib" -f win32/Makefile.gcc PREFIX="$cross" -j"$jobs" libz.a
zdir="$PWD/$zlib"
(
    cd "$ffmpeg"
    ./configure --target-os=mingw32 --arch=x86_64 --cross-prefix="$cross" \
        --disable-autodetect --disable-everything --disable-debug --disable-doc \
        --disable-ffplay --disable-ffprobe --disable-network --disable-avdevice \
        --extra-cflags="-I$zdir" --extra-ldflags="-L$zdir -static" --enable-zlib \
        --enable-protocol=file,pipe --enable-demuxer=mov,matroska,avi,mpegts,flv,ogg \
        --enable-decoder=h264,hevc,vp8,vp9,mpeg4,mpeg2video,mjpeg,prores,theora,aac,opus,vorbis,mp3,flac,pcm_s16le,pcm_s24le,ac3 \
        --enable-parser=h264,hevc,vp8,vp9,mpeg4video,mpegvideo,mjpeg,aac,opus,vorbis,mpegaudio,flac,ac3 \
        --enable-filter=fps,scale,format,transpose,hflip,vflip,showinfo,aresample,aformat \
        --enable-encoder=png,rawvideo,pcm_s16le --enable-muxer=image2pipe,rawvideo,pcm_s16le "$@"
    make -j"$jobs" ffmpeg.exe
)
mkdir -p bundle
cp "$ffmpeg/ffmpeg.exe" bundle/feather-ffmpeg.exe
cat "$ffmpeg/LICENSE.md" "$ffmpeg/COPYING.LGPLv2.1" "$zlib/LICENSE" > bundle/feather-ffmpeg-LICENSE.txt
