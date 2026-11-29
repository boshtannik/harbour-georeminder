#!/usr/bin/env python3
"""Generate the small WAV alerts shipped with GeoRemind.

No external dependencies: plain stdlib `wave`. The files are deterministic,
so they can be regenerated and compared byte-for-byte.
"""

from __future__ import annotations

import argparse
import math
import struct
import wave
from pathlib import Path

SAMPLE_RATE = 22050
FADE_SECS = 0.012
VOLUME = 0.42


def tone(freq: float, duration: float) -> list[float]:
    count = int(SAMPLE_RATE * duration)
    fade = max(1, int(SAMPLE_RATE * FADE_SECS))
    result = []
    for i in range(count):
        envelope = min(1.0, i / fade, (count - 1 - i) / fade)
        result.append(VOLUME * envelope * math.sin(2 * math.pi * freq * i / SAMPLE_RATE))
    return result


def sequence(notes: list[float], note_secs: float, gap_secs: float) -> list[float]:
    """Notes separated by equal silent gaps."""
    silence = [0.0] * int(SAMPLE_RATE * gap_secs)
    result: list[float] = []
    for index, freq in enumerate(notes):
        if index:
            result.extend(silence)
        result.extend(tone(freq, note_secs))
    return result


def write_wav(path: Path, samples: list[float]) -> None:
    frames = b"".join(
        struct.pack("<h", int(max(-1.0, min(1.0, sample)) * 32767)) for sample in samples
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as output:
        output.setnchannels(1)
        output.setsampwidth(2)
        output.setframerate(SAMPLE_RATE)
        output.writeframes(frames)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "qml" / "sounds",
        help="directory for generated WAV files",
    )
    args = parser.parse_args()

    # Mi + lyu-lyu-lyu: four notes, identical gaps between them.
    write_wav(
        args.out / "mi_la_la_la.wav",
        sequence([329.63, 440.0, 440.0, 440.0], 0.16, 0.16),
    )
    # Two short high beeps — the unobtrusive option.
    write_wav(args.out / "double_beep.wav", sequence([880.0, 880.0], 0.12, 0.14))
    # Three rising notes — the most noticeable option.
    write_wav(
        args.out / "rising.wav",
        sequence([523.25, 659.26, 783.99], 0.14, 0.14),
    )
    for path in sorted(args.out.glob("*.wav")):
        print(f"{path.name}: {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
