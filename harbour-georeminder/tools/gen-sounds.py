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
    return concatenate([tone(freq, note_secs) for freq in notes], gap_secs)


def concatenate(parts: list[list[float]], gap_secs: float) -> list[float]:
    """Join already generated fragments with equal silent gaps."""
    silence = [0.0] * int(SAMPLE_RATE * gap_secs)
    result: list[float] = []
    for index, part in enumerate(parts):
        if index:
            result.extend(silence)
        result.extend(part)
    return result


def bell_tone(freq: float, duration: float, decay_secs: float) -> list[float]:
    """A short bell-like tone: fundamental + harmonic with exponential decay."""
    count = int(SAMPLE_RATE * duration)
    fade = max(1, int(SAMPLE_RATE * 0.006))
    result: list[float] = []
    for i in range(count):
        t = i / SAMPLE_RATE
        envelope = min(1.0, i / fade) * math.exp(-t / decay_secs)
        wave = math.sin(2 * math.pi * freq * t) + 0.35 * math.sin(
            2 * math.pi * freq * 2 * t
        )
        result.append(VOLUME * envelope * wave)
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
    # Four short beeps — harder to miss in a pocket.
    write_wav(
        args.out / "urgent_beeps.wav",
        sequence([880.0, 880.0, 880.0, 880.0], 0.10, 0.10),
    )
    # Alternating two-tone siren.
    write_wav(
        args.out / "siren.wav",
        sequence([660.0, 880.0, 660.0, 880.0, 660.0, 880.0], 0.13, 0.05),
    )
    # Two bell-like chimes.
    write_wav(
        args.out / "bell.wav",
        concatenate(
            [bell_tone(1318.51, 0.55, 0.18), bell_tone(987.77, 0.55, 0.18)],
            0.16,
        ),
    )
    for path in sorted(args.out.glob("*.wav")):
        print(f"{path.name}: {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
