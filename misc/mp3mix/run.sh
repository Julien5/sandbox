#!/usr/bin/env bash

# https://pixabay.com/sound-effects/search/rain%20leaves/?order=ec&pagi=4

set -e
set -x

D=/home/julien/Downloads
WL1=${D}/waves_long.mp3
WL2=${D}/waves_long_2.mp3
WM1=${D}/waves_middle.mp3

FS1=${D}/fire_short_1.mp3
FL1=${D}/fire_long_1.mp3

RTL1=${D}/rain_thunder_long_1.mp3
RTS1=${D}/rain_thunder_short_1.mp3

RL1=${D}/rain_long_1.mp3
RL2=${D}/rain_long_2.mp3

python3 mix.py \
		${RTL1} 100 \
		${FL1} 50 \
		/tmp/thunder.mp3

python3 mix.py \
		${WL1} 100 \
		${RL2} 15 \
		${FL1} 30 \
		/tmp/waves.mp3

