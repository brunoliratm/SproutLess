#!/usr/bin/env python3
"""Reúne os avisos legais do jogo e das dependências do Cargo para cada plataforma."""

import argparse
import json
import subprocess
from pathlib import Path


def imprimir_arquivo(caminho):
    print(caminho.read_text(encoding="utf-8").rstrip())
    print()


def arquivos_de_licenca(pacote, diretorios):
    raiz = Path(pacote["manifest_path"]).parent
    prefixos = ("license", "copying", "notice", "copyright", "unlicense")
    arquivos = {
        caminho
        for caminho in raiz.iterdir()
        if caminho.is_file() and caminho.name.lower().startswith(prefixos)
    }
    if pacote["license_file"]:
        arquivos.add(raiz / pacote["license_file"])
    if (raiz / "licenses").is_dir():
        arquivos.update(caminho for caminho in (raiz / "licenses").rglob("*") if caminho.is_file())
    if pacote["name"] == "sdl2-sys":
        # As bindings Rust compartilham a licença do crate sdl2; o texto
        # Zlib do SDL também acompanha o código distribuído no crate.
        arquivos.add(diretorios[("sdl2", pacote["version"])] / "LICENSE")
        arquivos.add(raiz / "SDL" / "LICENSE.txt")
    if not arquivos:
        raise SystemExit(f"Aviso de licença não encontrado: {pacote['name']} {pacote['version']}")
    return sorted(arquivos)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    alvo = parser.add_mutually_exclusive_group()
    alvo.add_argument("--web", action="store_const", dest="target", const="wasm32-unknown-unknown")
    alvo.add_argument("--windows", action="store_const", dest="target", const="x86_64-pc-windows-gnu")
    plataforma = parser.parse_args().target or "x86_64-unknown-linux-gnu"
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--offline", "--locked", "--format-version", "1",
        "--filter-platform", plataforma,
    ]))
    ids_plataforma = {no["id"] for no in metadata["resolve"]["nodes"]}
    pacotes = [
        pacote for pacote in metadata["packages"]
        if pacote["source"] and pacote["id"] in ids_plataforma
    ]
    diretorios = {
        (pacote["name"], pacote["version"]): Path(pacote["manifest_path"]).parent
        for pacote in pacotes
    }

    print("Sproutless")
    print("Jogo e recursos próprios do projeto Sproutless.")
    print("Avisos de terceiros distribuídos com o executável:")
    print()
    for caminho in (Path("assets/lilita-one-OFL.txt"), Path("assets/nunito-OFL.txt")):
        print(f"--- {caminho.name} ---")
        imprimir_arquivo(caminho)

    nome = {
        "wasm32-unknown-unknown": "WebAssembly",
        "x86_64-pc-windows-gnu": "Windows x86-64",
        "x86_64-unknown-linux-gnu": "Linux x86-64",
    }[plataforma]
    print(f"Bibliotecas Rust e dependências de compilação ({nome})")
    print()
    for pacote in sorted(pacotes, key=lambda p: (p["name"], p["version"])):
        print(f"--- {pacote['name']} {pacote['version']} ---")
        print(f"Licença: {pacote['license']}")
        for caminho in arquivos_de_licenca(pacote, diretorios):
            print()
            print(caminho.name)
            imprimir_arquivo(caminho)
    print("Biblioteca padrão Rust: consulte rust-COPYRIGHT-library.html neste diretório.")


if __name__ == "__main__":
    main()
