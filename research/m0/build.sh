set -eu
export CARGO_HOME=$PWD/cargo CARGO_BUILD_JOBS=2
mkdir -p bin
for f in ${*:-du md parse}; do
  for platform in native wasm; do
    memory_pressure -Q
    opts="--bin probe"; src=target/release/probe; suffix=""
    if [ "$platform" = wasm ]; then opts="--lib --target wasm32-unknown-unknown"; src=target/wasm32-unknown-unknown/release/probe.wasm; suffix=".wasm"; fi
    /usr/bin/time -l cargo build --offline --locked --release -j2 --features "$f" $opts 2> "$f-$platform.log" || { tail -50 "$f-$platform.log"; break; }
    cp "$src" "bin/$f$suffix"
    grep -E 'Finished|real |resident set|footprint' "$f-$platform.log"
  done
done
