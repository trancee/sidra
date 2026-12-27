#!/bin/zsh
# PROTOTYPE (issue 115): full vs filter-stripped chip comparison over the filtered subtunes.
cd /Users/grosswilerp/Projects/sidra
while read t s; do d=/tmp/p115/$t-$s.dump
  [ -f $d ] || ./target/release/sidra dump files/$t.sid -s $s -o $d 2>/dev/null
  a=$(/tmp/p115/run.sh $d /tmp/p115/$t-$s | awk '{print $5, $7}')
  b=$(NOFILT=1 /tmp/p115/run.sh $d /tmp/p115/$t-$s-nf | awk '{print $5, $7}')
  echo "$t $s $a $b"
done < /tmp/p115/f40.txt
