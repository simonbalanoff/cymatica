import csv
import json
import math
import struct
import sys
import wave
import xml.etree.ElementTree as ET
from pathlib import Path


def validate(directory):
    root = Path(directory)
    run = json.loads((root / "run.json").read_text())
    assert run["schema_version"] == 1
    assert run["diffusion"]["calibrated"] is False
    assert 0 <= run["equilibrium_hellinger_squared"] <= 1
    assert 0 <= run["finite_time_particle_hellinger_squared"] <= 1
    assert math.isclose(
        run["particles"]["steps"] * run["particles"]["dt_s"],
        run["particles"]["duration_s"],
        abs_tol=1e-10,
    )
    ET.parse(root / "comparison.svg")
    for name in ("target.pgm", "equilibrium.pgm", "particles.pgm"):
        tokens = (root / name).read_text().split()
        assert tokens[0] == "P2"
        assert list(map(int, tokens[1:3])) == run["grid"]
        maximum = int(tokens[3])
        pixels = list(map(int, tokens[4:]))
        assert len(pixels) == math.prod(run["grid"])
        assert all(0 <= value <= maximum for value in pixels)
        assert sum(pixels) > 0
    with wave.open(str(root / "excitation.wav")) as audio:
        assert audio.getnchannels() == 1
        assert audio.getsampwidth() == 2
        assert audio.getframerate() == run["audio"]["sample_rate_hz"]
        count = audio.getnframes()
        assert count == round(run["audio"]["duration_s"] * audio.getframerate())
        samples = struct.unpack(f"<{count}h", audio.readframes(count))
        assert samples[0] == samples[-1] == 0
        assert max(map(abs, samples)) <= math.ceil(run["audio"]["monitor_gain"] * 32767)
        crossings = sum(a <= 0 < b for a, b in zip(samples, samples[1:]))
        observed = crossings / run["audio"]["duration_s"]
        assert abs(observed - run["drive_frequency_hz"]) < 1
    if run["candidates_evaluated"]:
        with (root / "candidates.csv").open() as handle:
            rows = list(csv.DictReader(handle))
        assert len(rows) == run["candidates_evaluated"]
        losses = [float(row["hellinger_squared"]) for row in rows]
        assert losses == sorted(losses)
        assert math.isclose(float(rows[0]["frequency_hz"]), run["drive_frequency_hz"], abs_tol=1e-9)
    print(f"Validated metadata, SVG, density images, and excitation WAV in {root}")


if __name__ == "__main__":
    validate(sys.argv[1])
