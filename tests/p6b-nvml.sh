#!/bin/bash
# p6b-nvml.sh — ONLY while the card is awake. sudo is required for -pl.
./p6-precondition.sh || exit $?
Q='power.draw,power.limit,power.default_limit,power.min_limit,power.max_limit,enforced.power.limit,clocks.sm,clocks.mem,temperature.gpu,utilization.gpu,clocks_throttle_reasons.active'
nvidia-smi --query-gpu="$Q" --format=csv,noheader,nounits
