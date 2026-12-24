#!/bin/sh
# Cria um volume NTFS em arquivo com o `mkntfs` e o enche com os casos de teste.
#
# Uso: linux.sh <imagem> <pasta de montagem> <bytes por setor>
# Exige root e o pacote `ntfs-3g`. O volume fica montado só para leitura.
set -eu
image=$1 mount=$2 sector=$3

truncate -s 200M "$image"
# Com setores de 4096 bytes, os registros também têm 4096.
mkntfs -F -Q -q -s "$sector" -p 0 -H 0 -S 0 "$image"
mkdir -p "$mount"
ntfs-3g -o streams_interface=windows "$image" "$mount"

cd "$mount"
head -c 100000 /dev/urandom > comum
touch vazio
printf pequeno > pequeno
printf x > 'ação 🦀.txt'
cp comum "$(printf 'n%.0s' $(seq 255))"
cp comum 'fluxo extra'
head -c 50000 /dev/urandom > 'fluxo extra:outro'
truncate -s 1G 'so buraco'
truncate -s 300M ilhas
for i in $(seq 0 999); do
    printf x | dd of=ilhas bs=1 seek=$((i * 262144)) conv=notrunc status=none
done
mkdir nomes muitos
cp comum nomes/original
for i in $(seq 200); do
    ln nomes/original "nomes/outro nome bem comprido $i"
done
for i in $(seq 3000); do
    head -c 3000 /dev/zero > "muitos/$i"
done
cd /
umount "$mount"
ntfs-3g -o ro,streams_interface=none "$image" "$mount"
