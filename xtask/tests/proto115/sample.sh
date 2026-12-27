#!/bin/zsh
cd /Users/grosswilerp/Projects/sidra
i=0; while read t s; do i=$((i+1)); tag=F; [ $i -gt 13 ] && tag=P; d=/tmp/p115/$t-$s.dump
a=$(/tmp/p115/run.sh $d /tmp/p115/$t-$s | awk '{print $5, $7}'); b=$(NOFILT=1 /tmp/p115/run.sh $d /tmp/p115/$t-$s-nf | awk '{print $5, $7}')
echo "$tag $t #$s full(snr lsd)=$a nofilt=$b"; done < /tmp/p115/sample.txt
