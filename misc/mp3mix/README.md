I need a python script to merge different mp3 files into one.

Input: a list of mp3 files, scale factors.
Output: one mp3 file.

1. The output file must have the same duration as the *longest* input file.
2. Shorter input files are repeated until they have this duration (the last repetition may be truncated).
3. Each file gets a scale factor (in percent, integer between 0 and 100) that modulates its volume. 

Example:
mix.py \
	file1.mp3 60 \
	file2.mp3 100 \
	file3.mp3 75 \
	output.mp3

Target platform is debian linux.
