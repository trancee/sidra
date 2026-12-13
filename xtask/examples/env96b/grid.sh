#!/bin/zsh
# PROTOTYPE (issue 96): joint grid over attack delay, decay/release delay, gate-on hold, gate-off hold.
for a in {0..10}; do for o in {0..10}; do for h in {0..4}; do for f in {0..4}; do echo "$a,$o,$h,$f"; done; done; done; done |
  xargs -P 12 -n 1 xtask/examples/env96b/one.sh
