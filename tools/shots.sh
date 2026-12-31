#!/bin/sh
# Pictures of the main moments, to look at: tools/shots.sh <cols>x<rows> [folder]
cd "$(dirname "$0")/.." || exit 1
size=$1; out=${2:-target/pics}; mkdir -p "$out"
export COLORTERM="${COLORTERM-truecolor}"
shot() { ./target/release/two-up --seed "${3:-5}" --still "$size" "$2" > "$out/$1-$size.txt" && python3 tools/picture.py "$size" "$out/$1-$size.txt" "$out/$1-$size.png"; }
shot title-1 2 & shot title-2 '>2' & shot title-3 '>>2' & shot title-4 '>>>2' &
shot bet '_' & shot up '__2' & shot land '__51' & shot lie '__54' & shot told '__582' & shot crowd '__585' &
shot help '_?' & shot about '>>i' &
wait
