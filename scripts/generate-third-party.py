#!/usr/bin/env python3
"""Genera THIRD-PARTY.md con las licencias de las dependencias de Cargo.

Uso: python3 scripts/generate-third-party.py > THIRD-PARTY.md
No necesita red: lee Cargo.lock/Cargo.toml mediante `cargo metadata`.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    metadata = subprocess.run(
        ["cargo", "metadata", "--format-version", "1"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    data = json.loads(metadata.stdout)
    packages = {package["id"]: package for package in data["packages"]}
    root = next(
        package for package in data["packages"] if package["name"] == "akgthumbs"
    )
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}

    reachable: set[str] = set()
    pending = [root["id"]]
    while pending:
        package_id = pending.pop()
        if package_id in reachable:
            continue
        reachable.add(package_id)
        for dependency in nodes[package_id]["deps"]:
            pending.append(dependency["pkg"])

    direct = {
        dependency["pkg"]
        for dependency in nodes[root["id"]]["deps"]
    }

    print("# Licencias de terceros")
    print()
    print(
        "AKGThumbs se distribuye bajo MIT OR Apache-2.0. Este archivo lista "
        "las dependencias que se enlazan en el binario y la ventana de "
        "configuración, con la licencia declarada por cada paquete."
    )
    print()
    print("Generado con `python3 scripts/generate-third-party.py`; no editar a mano.")
    print()
    print("## Dependencias directas")
    print()
    print("| Paquete | Versión | Licencia |")
    print("|---|---|---|")
    for package in sorted(
        (packages[package_id] for package_id in direct),
        key=lambda item: item["name"],
    ):
        license_name = package.get("license") or "sin licencia declarada"
        print(f"| {package['name']} | {package['version']} | {license_name} |")

    print()
    print("## Dependencias transitivas")
    print()
    print("| Paquete | Versión | Licencia |")
    print("|---|---|---|")
    for package in sorted(
        (
            packages[package_id]
            for package_id in reachable
            if package_id != root["id"] and package_id not in direct
        ),
        key=lambda item: (item["name"], item["version"]),
    ):
        license_name = package.get("license") or "sin licencia declarada"
        print(f"| {package['name']} | {package['version']} | {license_name} |")

    print()
    print("## Componentes del sistema")
    print()
    print("- **Qt 6** — The Qt Company, LGPL-3.0. La ventana de configuración")
    print("  enlaza dinámicamente Qt Widgets; el thumbnailer Rust no usa Qt.")
    print("- **KDialog** — KDE, GPL-2.0-or-later. Interfaz alternativa si no se")
    print("  compila la ventana Qt.")
    print("- **UnRAR** — RARLAB, licencia UnRAR. Se usa solo para extraer RAR.")
    print("  <https://www.rarlab.com/license.htm>")
    print("- **DarkThumbs** — fire-eggs. Inspiración de la estrategia; no se usa")
    print("  su código y el repositorio no declara una licencia.")
    print("  <https://github.com/fire-eggs/DarkThumbs>")
    return 0


if __name__ == "__main__":
    sys.exit(main())
