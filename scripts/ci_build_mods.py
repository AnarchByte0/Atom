#!/usr/bin/env python3
"""Build runnable Atom Fabric & Server thin pure-Java JARs without Gradle."""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import shutil
import subprocess
import urllib.parse
import urllib.request
import zipfile

USER_AGENT = "AnarchByte0/Atom-CI/0.1.4 (https://github.com/AnarchByte0/Atom)"
MC_VERSION = "26.3"
MC_LABEL = "26.2-26.4.x"
FABRIC_LOADER_VERSION = "0.20.1"
FABRIC_API_VERSION = "0.170.0+26.3"
MODRINTH_API = "https://api.modrinth.com/v2"
MOJANG_MANIFEST = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"
FABRIC_MAVEN = "https://maven.fabricmc.net"


def fetch_json(url: str) -> object:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode("utf-8"))


def download_file(url: str, dest: pathlib.Path) -> pathlib.Path:
    if dest.exists() and dest.stat().st_size > 0:
        return dest
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(dest.suffix + ".part")
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=120) as resp, tmp.open("wb") as f:
        shutil.copyfileobj(resp, f)
    tmp.replace(dest)
    return dest


def download_modrinth_jar(slug: str, cache_dir: pathlib.Path) -> pathlib.Path:
    queries = [
        f'{MODRINTH_API}/project/{slug}/version?loaders={urllib.parse.quote(json.dumps(["fabric"]))}&game_versions={urllib.parse.quote(json.dumps([MC_VERSION]))}',
        f'{MODRINTH_API}/project/{slug}/version?loaders={urllib.parse.quote(json.dumps(["fabric"]))}',
    ]
    for q in queries:
        versions = fetch_json(q)
        if isinstance(versions, list) and versions:
            for ver in versions:
                files = ver.get("files") or []
                primary = next((f for f in files if f.get("primary")), files[0] if files else None)
                if primary and primary.get("url") and primary.get("filename", "").endswith(".jar"):
                    dest = cache_dir / "modrinth" / slug / primary["filename"]
                    print(f"[deps] Modrinth {slug}: {primary['filename']}")
                    return download_file(primary["url"], dest)
    raise RuntimeError(f"Could not find Fabric JAR for Modrinth project '{slug}'")


def fetch_minecraft_and_libs(cache_dir: pathlib.Path) -> tuple[pathlib.Path, list[pathlib.Path]]:
    manifest = fetch_json(MOJANG_MANIFEST)
    assert isinstance(manifest, dict)
    entry = next((v for v in manifest["versions"] if v["id"] == MC_VERSION), None)
    if entry is None:
        raise RuntimeError(f"Minecraft version '{MC_VERSION}' not found in Mojang manifest")

    meta_path = cache_dir / "mojang" / f"{MC_VERSION}.json"
    if not meta_path.exists():
        meta_path.parent.mkdir(parents=True, exist_ok=True)
        meta_path.write_text(json.dumps(fetch_json(entry["url"])), encoding="utf-8")
    meta = json.loads(meta_path.read_text(encoding="utf-8"))

    client_url = meta["downloads"]["client"]["url"]
    client_jar = download_file(client_url, cache_dir / "mojang" / f"minecraft-{MC_VERSION}-client.jar")

    lib_jars: list[pathlib.Path] = []
    for lib in meta.get("libraries", []):
        artifact = (lib.get("downloads") or {}).get("artifact")
        if not artifact or not artifact.get("url") or not artifact.get("path"):
            continue
        # Skip platform-specific native-only bundles when compiling pure Java
        path_str = artifact["path"]
        if "-natives-" in path_str:
            continue
        dest = cache_dir / "libraries" / path_str
        lib_jars.append(download_file(artifact["url"], dest))

    return client_jar, lib_jars


def fetch_fabric_deps(cache_dir: pathlib.Path) -> tuple[pathlib.Path, list[pathlib.Path]]:
    loader_url = (
        f"{FABRIC_MAVEN}/net/fabricmc/fabric-loader/{FABRIC_LOADER_VERSION}/"
        f"fabric-loader-{FABRIC_LOADER_VERSION}.jar"
    )
    loader_jar = download_file(loader_url, cache_dir / "fabric" / f"fabric-loader-{FABRIC_LOADER_VERSION}.jar")

    fapi_url = (
        f"{FABRIC_MAVEN}/net/fabricmc/fabric-api/fabric-api/{FABRIC_API_VERSION}/"
        f"fabric-api-{FABRIC_API_VERSION}.jar"
    )
    fapi_jar = download_file(fapi_url, cache_dir / "fabric" / f"fabric-api-{FABRIC_API_VERSION}.jar")

    nested_dir = cache_dir / "fabric" / f"fapi-nested-{FABRIC_API_VERSION}"
    nested_jars: list[pathlib.Path] = []
    if nested_dir.exists() and any(nested_dir.glob("*.jar")):
        nested_jars = sorted(nested_dir.glob("*.jar"))
    else:
        nested_dir.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(fapi_jar, "r") as zf:
            for name in zf.namelist():
                if name.startswith("META-INF/jars/") and name.endswith(".jar"):
                    out_file = nested_dir / pathlib.PurePosixPath(name).name
                    with zf.open(name) as src, out_file.open("wb") as dst:
                        shutil.copyfileobj(src, dst)
                    nested_jars.append(out_file)

    return loader_jar, [fapi_jar, *nested_jars]


def run_javac(sources: list[pathlib.Path], out_dir: pathlib.Path, classpath: list[pathlib.Path], work_dir: pathlib.Path) -> None:
    if not sources:
        raise RuntimeError(f"No Java sources found for output {out_dir}")
    out_dir.mkdir(parents=True, exist_ok=True)
    args_file = work_dir / f"javac-{out_dir.name}.args"
    lines = ["--release", "25", "-encoding", "UTF-8"]
    if classpath:
        cp_str = os.pathsep.join(str(p).replace("\\", "/") for p in classpath)
        lines.extend(["-cp", f'"{cp_str}"'])
    lines.extend(["-d", f'"{str(out_dir).replace(chr(92), "/")}"'])
    lines.extend(f'"{str(s).replace(chr(92), "/")}"' for s in sorted(sources))
    args_file.write_text("\n".join(lines) + "\n", encoding="utf-8")
    subprocess.run(["javac", f"@{args_file}"], check=True)


def package_jar(stage_dir: pathlib.Path, jar_path: pathlib.Path) -> None:
    jar_path.parent.mkdir(parents=True, exist_ok=True)
    if jar_path.exists():
        jar_path.unlink()
    subprocess.run(["jar", "cf", str(jar_path), "-C", str(stage_dir), "."], check=True)


def copy_tree(src: pathlib.Path, dst: pathlib.Path) -> None:
    for root, _, files in os.walk(src):
        rel = pathlib.Path(root).relative_to(src)
        target_dir = dst / rel
        target_dir.mkdir(parents=True, exist_ok=True)
        for fname in files:
            shutil.copy2(pathlib.Path(root) / fname, target_dir / fname)


def main() -> None:
    parser = argparse.ArgumentParser(description="Build Atom Fabric and Server JARs")
    parser.add_argument("--version", required=True, help="Release version without leading 'v'")
    parser.add_argument("--out-dir", required=True, help="Output directory for JAR artifacts")
    parser.add_argument(
        "--cache-dir",
        default=str(pathlib.Path(".cache") / "atom-java-deps"),
        help="Cache directory for Mojang/Fabric/Modrinth dependencies",
    )
    args = parser.parse_args()

    repo = pathlib.Path(__file__).resolve().parent.parent
    out_dir = pathlib.Path(args.out_dir).resolve()
    cache_dir = pathlib.Path(args.cache_dir).resolve()
    work_dir = repo / "mod" / "build" / "ci-work"

    if work_dir.exists():
        shutil.rmtree(work_dir)
    work_dir.mkdir(parents=True, exist_ok=True)
    out_dir.mkdir(parents=True, exist_ok=True)

    print(f"[build] Fetching MC {MC_VERSION} + libraries...")
    mc_jar, lib_jars = fetch_minecraft_and_libs(cache_dir)
    print(f"[build] MC jar ready ({mc_jar.stat().st_size:,} bytes), {len(lib_jars)} library jars")

    print(f"[build] Fetching Fabric Loader {FABRIC_LOADER_VERSION} + Fabric API {FABRIC_API_VERSION}...")
    loader_jar, fapi_jars = fetch_fabric_deps(cache_dir)
    print(f"[build] Fabric deps ready ({len(fapi_jars)} jars)")

    modmenu_jar = download_modrinth_jar("modmenu", cache_dir)
    spr_jar = download_modrinth_jar("sound-physics-remastered", cache_dir)

    common_classes = work_dir / "common-classes"
    fabric_classes = work_dir / "fabric-classes"
    server_classes = work_dir / "server-classes"

    # 1. Compile mod/common
    common_src = list((repo / "mod" / "common" / "src" / "main" / "java").rglob("*.java"))
    print(f"[javac] Compiling mod/common ({len(common_src)} files)...")
    run_javac(common_src, common_classes, [], work_dir)

    # 2. Compile mod/fabric
    fabric_src = list((repo / "mod" / "fabric" / "src" / "main" / "java").rglob("*.java"))
    fabric_cp = [common_classes, mc_jar, *lib_jars, loader_jar, *fapi_jars, modmenu_jar, spr_jar]
    print(f"[javac] Compiling mod/fabric ({len(fabric_src)} files)...")
    run_javac(fabric_src, fabric_classes, fabric_cp, work_dir)

    # 3. Package Fabric JAR (no '-client' suffix)
    fabric_stage = work_dir / "stage-fabric"
    copy_tree(common_classes, fabric_stage)
    copy_tree(fabric_classes, fabric_stage)
    copy_tree(repo / "mod" / "fabric" / "src" / "main" / "resources", fabric_stage)
    fabric_jar = out_dir / f"atom-{args.version}+mc{MC_LABEL}-fabric.jar"
    package_jar(fabric_stage, fabric_jar)

    with zipfile.ZipFile(fabric_jar, "r") as zf:
        if "fabric.mod.json" not in zf.namelist():
            raise RuntimeError(f"fabric.mod.json missing from {fabric_jar}")
    print(f"[ok] {fabric_jar.name} ({fabric_jar.stat().st_size:,} bytes)")

    # 4. Compile mod/server core + Fabric server adapter
    server_root = repo / "mod" / "server" / "src" / "main" / "java" / "dev" / "atom" / "voice" / "server"
    server_src = list(server_root.glob("*.java")) + list((server_root / "fabric").glob("*.java"))
    server_cp = [common_classes, mc_jar, *lib_jars, loader_jar, *fapi_jars]
    print(f"[javac] Compiling mod/server ({len(server_src)} files: core + fabric)...")
    run_javac(server_src, server_classes, server_cp, work_dir)

    # 5. Package Server JAR
    server_stage = work_dir / "stage-server"
    copy_tree(common_classes, server_stage)
    copy_tree(server_classes, server_stage)
    copy_tree(repo / "mod" / "server" / "src" / "main" / "resources", server_stage)
    server_jar = out_dir / f"atom-{args.version}+mc{MC_LABEL}-server.jar"
    package_jar(server_stage, server_jar)
    print(f"[ok] {server_jar.name} ({server_jar.stat().st_size:,} bytes)")

    shutil.rmtree(work_dir, ignore_errors=True)


if __name__ == "__main__":
    main()
