#!/usr/bin/env python3
"""Mix several mp3 files into one.

Usage:
    mix.py file1.mp3 60 file2.mp3 100 file3.mp3 75 output.mp3

- Output duration equals the longest input.
- Shorter inputs are looped until that duration (last repetition truncated).
- Each input has a volume scale in percent (integer, 0-100).

Requires ffmpeg and ffprobe (Debian: apt install ffmpeg, version >= 4.4).
"""

import shutil
import subprocess
import sys
from pathlib import Path


def die(msg: str) -> None:
    print(f"error: {msg}", file=sys.stderr)
    sys.exit(1)


def parse_args(argv):
    args = argv[1:]
    if len(args) < 3 or len(args) % 2 != 1:
        die(
            "usage: mix.py FILE1 PERCENT1 [FILE2 PERCENT2 ...] OUTPUT\n"
            "  e.g. mix.py a.mp3 60 b.mp3 100 out.mp3"
        )
    *pairs, output = args
    inputs = []
    for i in range(0, len(pairs), 2):
        path, pct = pairs[i], pairs[i + 1]
        if not Path(path).is_file():
            die(f"input file not found: {path}")
        try:
            pct_int = int(pct)
        except ValueError:
            die(f"scale factor must be an integer, got {pct!r} for {path}")
        if not 0 <= pct_int <= 100:
            die(f"scale factor must be between 0 and 100, got {pct_int} for {path}")
        inputs.append((path, pct_int))
    return inputs, output


def probe_duration(path: str) -> float:
    result = subprocess.run(
        [
            "ffprobe", "-v", "error",
            "-show_entries", "format=duration",
            "-of", "default=noprint_wrappers=1:nokey=1",
            path,
        ],
        capture_output=True, text=True,
    )
    if result.returncode != 0:
        die(f"ffprobe failed on {path}: {result.stderr.strip()}")
    try:
        return float(result.stdout.strip())
    except ValueError:
        die(f"could not determine duration of {path}")


def main() -> None:
    for tool in ("ffmpeg", "ffprobe"):
        if shutil.which(tool) is None:
            die(f"{tool} not found; install it with: sudo apt install ffmpeg")

    inputs, output = parse_args(sys.argv)
    longest = max(probe_duration(p) for p, _ in inputs)

    cmd = ["ffmpeg", "-y", "-hide_banner", "-loglevel", "error"]
    for path, _ in inputs:
        # Loop each input forever; the output is cut at `longest` via -t.
        cmd += ["-stream_loop", "-1", "-i", path]

    filters = []
    for i, (_, pct) in enumerate(inputs):
        # Normalise format so inputs with different rates/layouts mix cleanly.
        filters.append(
            f"[{i}:a]aformat=sample_rates=44100:channel_layouts=stereo,"
            f"volume={pct / 100:.4f}[a{i}]"
        )
    labels = "".join(f"[a{i}]" for i in range(len(inputs)))
    # normalize=0: plain sum of the scaled inputs (no automatic 1/N attenuation).
    # alimiter guards against clipping when the sum exceeds full scale.
    filters.append(
        f"{labels}amix=inputs={len(inputs)}:normalize=0:duration=longest,"
        f"alimiter=limit=0.95[out]"
    )

    cmd += [
        "-filter_complex", ";".join(filters),
        "-map", "[out]",
        "-t", f"{longest:.6f}",
        "-c:a", "libmp3lame", "-q:a", "2",
        output,
    ]

    result = subprocess.run(cmd)
    if result.returncode != 0:
        die("ffmpeg failed")
    print(f"wrote {output} ({longest:.2f}s, {len(inputs)} inputs)")


if __name__ == "__main__":
    main()
