"""Drive one hidden LAN match at a time, using the actual guest clients."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser()
parser.add_argument("screens", type=Path)
parser.add_argument("modes", nargs="*")
parser.add_argument("--players", type=int, choices=(2, 3, 4), default=2)
options = parser.parse_args()
if options.players > 2 and "defesa" in options.modes:
    parser.error("Guardiões aceita até 2 jogadores.")
roles = ("host", "guest", "guest2", "guest3")[:options.players]
options.screens.mkdir(exist_ok=True, parents=True)
exe = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "debug" / "broto-bravo"
env = dict(os.environ, SDL_VIDEODRIVER="offscreen", SDL_AUDIODRIVER="dummy",
           LP_NUM_THREADS="1", MESA_GLTHREAD="false")
env["BROTO_TEST_PLAYERS"] = str(options.players)
default_modes = (["defesa"] if options.players == 2 else []) + ["equipes", "dominio", "escolta"]
for mode in options.modes or default_modes:
    for side in (["ally"] if mode == "defesa" else ["ally", "rival"]):
        with tempfile.TemporaryDirectory() as shared:
            pcs = []
            try:
                for role in roles:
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
