"""Open two hidden debug clients, drive the menus and test the local match."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser()
parser.add_argument("screens", type=Path)
parser.add_argument("modes", nargs="*")
options = parser.parse_args()
options.screens.mkdir(exist_ok=True, parents=True)
exe = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "debug" / "broto-bravo"
env = dict(os.environ, SDL_VIDEODRIVER="offscreen", SDL_AUDIODRIVER="dummy",
           LP_NUM_THREADS="1", MESA_GLTHREAD="false")
for mode in options.modes or ["defesa", "equipes", "dominio", "escolta"]:
    for side in (["ally"] if mode == "defesa" else ["ally", "rival"]):
        with tempfile.TemporaryDirectory() as shared:
            pcs = []
            try:
                for role in ("host", "guest"):
                    pcs.append(subprocess.Popen(
                        [exe, "dupla", role, mode, side, options.screens, shared], env=env))
                results = [p.wait(timeout=75) for p in pcs]
                if any(results):
                    raise SystemExit(f"Falha em {mode} {side} {results}")
            finally:
                for p in pcs:
                    if p.poll() is None:
                        p.terminate()
                        p.wait(timeout=5)
