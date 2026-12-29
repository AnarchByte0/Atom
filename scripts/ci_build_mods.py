#!/usr/bin/env python3
"""Build per-MC Atom Fabric JAR and 4-platform universal Server JAR (Fabric, NeoForge, Paper/Purpur, Velocity)."""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import re
import shutil
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile

USER_AGENT = "AnarchByte0/Atom-CI/0.1.7 (https://github.com/AnarchByte0/Atom)"
FABRIC_LOADER_VERSION = "0.20.1"
MODRINTH_API = "https://api.modrinth.com/v2"
MOJANG_MANIFEST = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"
FABRIC_MAVEN = "https://maven.fabricmc.net"
PAPER_API_URL = (
    "https://repo.papermc.io/repository/maven-public/io/papermc/paper/paper-api/"
    "26.4.1.build.91-beta/paper-api-26.4.1.build.91-beta.jar"
)
ADVENTURE_API_URL = "https://repo1.maven.org/maven2/net/kyori/adventure-api/5.2.0/adventure-api-5.2.0.jar"
ADVENTURE_KEY_URL = "https://repo1.maven.org/maven2/net/kyori/adventure-key/5.2.0/adventure-key-5.2.0.jar"
EXAMINATION_API_URL = "https://repo1.maven.org/maven2/net/kyori/examination-api/1.3.0/examination-api-1.3.0.jar"
JETBRAINS_ANNOTATIONS_URL = "https://repo1.maven.org/maven2/org/jetbrains/annotations/26.0.2/annotations-26.0.2.jar"
BUNGEECORD_CHAT_URL = "https://repo1.maven.org/maven2/net/md-5/bungeecord-chat/1.20-R0.2/bungeecord-chat-1.20-R0.2.jar"
VELOCITY_META_URL = (
    "https://repo.papermc.io/repository/maven-public/com/velocitypowered/"
    "velocity-api/3.4.0-SNAPSHOT/maven-metadata.xml"
)
GUICE_URL = "https://repo1.maven.org/maven2/com/google/inject/guice/7.0.0/guice-7.0.0.jar"
JAKARTA_INJECT_URL = "https://repo1.maven.org/maven2/jakarta/inject/jakarta.inject-api/2.0.1/jakarta.inject-api-2.0.1.jar"
JAVAX_INJECT_URL = "https://repo1.maven.org/maven2/javax/inject/javax.inject/1/javax.inject-1.jar"
NEOFORGE_UNIVERSAL_URL = (
    "https://maven.neoforged.net/releases/net/neoforged/neoforge/"
    "26.4.1.7-beta/neoforge-26.4.1.7-beta-universal.jar"
)
NEOFORGE_LOADER_URL = (
    "https://maven.neoforged.net/releases/net/neoforged/fancymodloader/loader/"
    "13.0.5/loader-13.0.5.jar"
)
NEOFORGE_BUS_URL = (
    "https://maven.neoforged.net/releases/net/neoforged/bus/"
    "8.0.5/bus-8.0.5.jar"
)
NEOFORGE_MERGETOOL_API_URL = (
    "https://maven.neoforged.net/releases/net/neoforged/mergetool/"
    "2.0.0/mergetool-2.0.0-api.jar"
)


def fetch_text(url: str) -> str:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return resp.read().decode("utf-8")


def fetch_json(url: str) -> object:
    return json.loads(fetch_text(url))


def download_file(url: str, dest: pathlib.Path) -> pathlib.Path:
    if dest.exists() and dest.stat().st_size > 0:
        return dest
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(dest.suffix + ".part")
    for attempt in range(4):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(req, timeout=120) as resp, tmp.open("wb") as f:
                shutil.copyfileobj(resp, f)
            tmp.replace(dest)
            return dest
        except urllib.error.HTTPError as e:
            if e.code in (429, 500, 502, 503, 504) and attempt < 3:
                wait = 2 ** (attempt + 1)
                print(f"[deps] HTTP {e.code} for {url}, retrying in {wait}s...")
                time.sleep(wait)
                continue
            raise
        except urllib.error.URLError as e:
            if attempt < 3:
                wait = 2 ** (attempt + 1)
                print(f"[deps] URLError ({e}) for {url}, retrying in {wait}s...")
                time.sleep(wait)
                continue
            raise
    return dest


def download_modrinth_jar(slug: str, mc_version: str, cache_dir: pathlib.Path) -> pathlib.Path:
    queries = [
        f'{MODRINTH_API}/project/{slug}/version?loaders={urllib.parse.quote(json.dumps(["fabric"]))}&game_versions={urllib.parse.quote(json.dumps([mc_version]))}',
        f'{MODRINTH_API}/project/{slug}/version?loaders={urllib.parse.quote(json.dumps(["fabric"]))}&game_versions={urllib.parse.quote(json.dumps(["26.3"]))}',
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


def fetch_minecraft_and_libs(mc_version: str, cache_dir: pathlib.Path) -> tuple[pathlib.Path, list[pathlib.Path]]:
    manifest = fetch_json(MOJANG_MANIFEST)
    assert isinstance(manifest, dict)
    entry = next((v for v in manifest["versions"] if v["id"] == mc_version), None)
    if entry is None:
        raise RuntimeError(f"Minecraft version '{mc_version}' not found in Mojang manifest")

    meta_path = cache_dir / "mojang" / f"{mc_version}.json"
    if not meta_path.exists():
        meta_path.parent.mkdir(parents=True, exist_ok=True)
        meta_path.write_text(json.dumps(fetch_json(entry["url"])), encoding="utf-8")
    meta = json.loads(meta_path.read_text(encoding="utf-8"))

    client_url = meta["downloads"]["client"]["url"]
    client_jar = download_file(client_url, cache_dir / "mojang" / f"minecraft-{mc_version}-client.jar")

    lib_jars: list[pathlib.Path] = []
    for lib in meta.get("libraries", []):
        artifact = (lib.get("downloads") or {}).get("artifact")
        if not artifact or not artifact.get("url") or not artifact.get("path"):
            continue
        path_str = artifact["path"]
        if "-natives-" in path_str:
            continue
        dest = cache_dir / "libraries" / path_str
        lib_jars.append(download_file(artifact["url"], dest))

    return client_jar, lib_jars


def fetch_fabric_deps(fabric_api_version: str, cache_dir: pathlib.Path) -> tuple[pathlib.Path, list[pathlib.Path]]:
    loader_url = (
        f"{FABRIC_MAVEN}/net/fabricmc/fabric-loader/{FABRIC_LOADER_VERSION}/"
        f"fabric-loader-{FABRIC_LOADER_VERSION}.jar"
    )
    loader_jar = download_file(loader_url, cache_dir / "fabric" / f"fabric-loader-{FABRIC_LOADER_VERSION}.jar")

    fapi_url = (
        f"{FABRIC_MAVEN}/net/fabricmc/fabric-api/fabric-api/{fabric_api_version}/"
        f"fabric-api-{fabric_api_version}.jar"
    )
    fapi_jar = download_file(fapi_url, cache_dir / "fabric" / f"fabric-api-{fabric_api_version}.jar")

    nested_dir = cache_dir / "fabric" / f"fapi-nested-{fabric_api_version}"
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


def fetch_server_apis(cache_dir: pathlib.Path) -> dict[str, list[pathlib.Path]]:
    srv = cache_dir / "server-apis"
    paper_jar = download_file(PAPER_API_URL, srv / "paper-api-26.4.1.build.91-beta.jar")
    bungee_chat_jar = download_file(BUNGEECORD_CHAT_URL, srv / "bungeecord-chat-1.20-R0.2.jar")
    adv_api_jar = download_file(ADVENTURE_API_URL, srv / "adventure-api-5.2.0.jar")
    adv_key_jar = download_file(ADVENTURE_KEY_URL, srv / "adventure-key-5.2.0.jar")
    exam_api_jar = download_file(EXAMINATION_API_URL, srv / "examination-api-1.3.0.jar")
    jb_ann_jar = download_file(JETBRAINS_ANNOTATIONS_URL, srv / "annotations-26.0.2.jar")

    vel_xml = fetch_text(VELOCITY_META_URL)
    m = re.search(
        r"<snapshotVersion>\s*<extension>jar</extension>\s*<value>([^<]+)</value>",
        vel_xml,
        re.DOTALL,
    )
    if not m:
        raise RuntimeError("Could not resolve Velocity 3.4.0-SNAPSHOT jar version")
    vel_ver = m.group(1).strip()
    vel_url = (
        f"https://repo.papermc.io/repository/maven-public/com/velocitypowered/"
        f"velocity-api/3.4.0-SNAPSHOT/velocity-api-{vel_ver}.jar"
    )
    vel_jar = download_file(vel_url, srv / f"velocity-api-{vel_ver}.jar")
    guice_jar = download_file(GUICE_URL, srv / "guice-7.0.0.jar")
    jakarta_jar = download_file(JAKARTA_INJECT_URL, srv / "jakarta.inject-api-2.0.1.jar")
    javax_jar = download_file(JAVAX_INJECT_URL, srv / "javax.inject-1.jar")

    nf_universal = download_file(NEOFORGE_UNIVERSAL_URL, srv / "neoforge-26.4.1.7-beta-universal.jar")
    nf_loader = download_file(NEOFORGE_LOADER_URL, srv / "fml-loader-13.0.5.jar")
    nf_bus = download_file(NEOFORGE_BUS_URL, srv / "neoforge-bus-8.0.5.jar")
    nf_mergetool_api = download_file(NEOFORGE_MERGETOOL_API_URL, srv / "mergetool-2.0.0-api.jar")

    return {
        "paper": [paper_jar, bungee_chat_jar, adv_api_jar, adv_key_jar, exam_api_jar, jb_ann_jar],
        "velocity": [vel_jar, guice_jar, jakarta_jar, javax_jar, adv_api_jar, adv_key_jar, exam_api_jar, jb_ann_jar],
        "neoforge": [nf_universal, nf_loader, nf_bus, nf_mergetool_api, jb_ann_jar],
    }


def run_javac(
    label: str,
    sources: list[pathlib.Path],
    out_dir: pathlib.Path,
    classpath: list[pathlib.Path],
    work_dir: pathlib.Path,
) -> None:
    if not sources:
        raise RuntimeError(f"No Java sources found for {label}")
    out_dir.mkdir(parents=True, exist_ok=True)
    args_file = work_dir / f"javac-{label}.args"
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


def stamp_fabric_mod_json(stage_dir: pathlib.Path, full_version: str) -> None:
    fmj = stage_dir / "fabric.mod.json"
    data = json.loads(fmj.read_text(encoding="utf-8"))
    data["version"] = full_version
    fmj.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def stamp_neoforge_toml(stage_dir: pathlib.Path, full_version: str) -> None:
    toml_path = stage_dir / "META-INF" / "neoforge.mods.toml"
    text = toml_path.read_text(encoding="utf-8")
    updated, count = re.subn(
        r'(?m)^version\s*=\s*"[^"]*"',
        f'version = "{full_version}"',
        text,
        count=1,
    )
    if count != 1:
        raise RuntimeError(f"Failed to stamp version in {toml_path}")
    toml_path.write_text(updated, encoding="utf-8")


def stamp_server_manifests(stage_dir: pathlib.Path, version: str, full_version: str) -> None:
    stamp_fabric_mod_json(stage_dir, full_version)
    stamp_neoforge_toml(stage_dir, full_version)

    for yml_name in ("plugin.yml", "paper-plugin.yml"):
        yml_path = stage_dir / yml_name
        if yml_path.exists():
            text = yml_path.read_text(encoding="utf-8")
            updated, count = re.subn(
                r"(?m)^version:\s*'[^']*'",
                f"version: '{version}'",
                text,
                count=1,
            )
            if count != 1:
                raise RuntimeError(f"Failed to stamp version in {yml_path}")
            yml_path.write_text(updated, encoding="utf-8")

    vel_path = stage_dir / "velocity-plugin.json"
    if vel_path.exists():
        data = json.loads(vel_path.read_text(encoding="utf-8"))
        data["version"] = version
        vel_path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def verify_native_loader_version(repo: pathlib.Path, expected_version: str) -> None:
    core_java = repo / "mod" / "common" / "src" / "main" / "java" / "dev" / "atom" / "voice" / "AtomClientCore.java"
    text = core_java.read_text(encoding="utf-8")
    m = re.search(r'DEFAULT_VERSION\s*=\s*"([^"]+)"', text)
    if not m:
        raise RuntimeError(f"Could not find DEFAULT_VERSION in {core_java}")
    actual = m.group(1)
    if actual != expected_version:
        raise RuntimeError(
            f"Version mismatch: AtomClientCore.DEFAULT_VERSION is '{actual}' but --version is '{expected_version}'. "
            "Sync DEFAULT_VERSION so the released JAR downloads the matching native library."
        )


def main() -> None:
    parser = argparse.ArgumentParser(description="Build Atom Fabric and Universal Server JARs")
    parser.add_argument("--version", required=True, help="Release version without leading 'v'")
    parser.add_argument("--mc-version", default="26.3", help="Target Mojang Minecraft version ID")
    parser.add_argument("--fabric-api", default="0.170.0+26.3", help="Fabric API Maven version")
    parser.add_argument("--mc-label", default="26.3", help="Version label used in output JAR filenames")
    parser.add_argument("--out-dir", required=True, help="Output directory for JAR artifacts")
    parser.add_argument(
        "--cache-dir",
        default=str(pathlib.Path(".cache") / "atom-java-deps"),
        help="Cache directory for downloaded dependencies",
    )
    args = parser.parse_args()

    repo = pathlib.Path(__file__).resolve().parent.parent
    verify_native_loader_version(repo, args.version)
    out_dir = pathlib.Path(args.out_dir).resolve()
    cache_dir = pathlib.Path(args.cache_dir).resolve()
    work_dir = repo / "mod" / "build" / f"ci-work-{args.mc_label}"

    if work_dir.exists():
        shutil.rmtree(work_dir)
    work_dir.mkdir(parents=True, exist_ok=True)
    out_dir.mkdir(parents=True, exist_ok=True)

    print(f"[build] MC={args.mc_version} (label={args.mc_label}), Fabric API={args.fabric_api}")
    mc_jar, lib_jars = fetch_minecraft_and_libs(args.mc_version, cache_dir)
    print(f"[build] MC jar ready ({mc_jar.stat().st_size:,} bytes), {len(lib_jars)} library jars")

    loader_jar, fapi_jars = fetch_fabric_deps(args.fabric_api, cache_dir)
    modmenu_jar = download_modrinth_jar("modmenu", args.mc_version, cache_dir)
    spr_jar = download_modrinth_jar("sound-physics-remastered", args.mc_version, cache_dir)
    srv_apis = fetch_server_apis(cache_dir)

    common_classes = work_dir / "common-classes"
    fabric_classes = work_dir / "fabric-classes"
    server_classes = work_dir / "server-classes"

    # 1. Compile mod/common
    common_src = list((repo / "mod" / "common" / "src" / "main" / "java").rglob("*.java"))
    print(f"[javac] mod/common ({len(common_src)} files)...")
    run_javac("common", common_src, common_classes, [], work_dir)

    # 2. Compile mod/fabric (main + MC-version compatibility shim) + mod/neoforge -> unified JAR
    if args.mc_version.startswith("26.2"):
        compat_name = "mc26_2"
    elif args.mc_version.startswith("26.3"):
        compat_name = "mc26_3"
    else:
        compat_name = "mc26_4"
    compat_src = list((repo / "mod" / "fabric" / "src" / compat_name / "java").rglob("*.java"))
    fabric_src = list((repo / "mod" / "fabric" / "src" / "main" / "java").rglob("*.java")) + compat_src
    fabric_cp = [common_classes, mc_jar, *lib_jars, loader_jar, *fapi_jars, modmenu_jar, spr_jar]
    print(f"[javac] mod/fabric ({len(fabric_src)} files, shim={compat_name})...")
    run_javac("fabric", fabric_src, fabric_classes, fabric_cp, work_dir)

    neoforge_classes = work_dir / "neoforge-classes"
    neo_compat_src = list((repo / "mod" / "neoforge" / "src" / compat_name / "java").rglob("*.java"))
    neoforge_src = list((repo / "mod" / "neoforge" / "src" / "main" / "java").rglob("*.java")) + neo_compat_src
    neoforge_cp = [common_classes, mc_jar, *srv_apis["neoforge"], *lib_jars]
    print(f"[javac] mod/neoforge ({len(neoforge_src)} files, shim={compat_name})...")
    run_javac("neoforge", neoforge_src, neoforge_classes, neoforge_cp, work_dir)

    client_stage = work_dir / "stage-client"
    copy_tree(common_classes, client_stage)
    copy_tree(fabric_classes, client_stage)
    copy_tree(neoforge_classes, client_stage)
    copy_tree(repo / "mod" / "fabric" / "src" / "main" / "resources", client_stage)
    copy_tree(repo / "mod" / "neoforge" / "src" / "main" / "resources", client_stage)
    stamp_fabric_mod_json(client_stage, f"{args.version}+mc{args.mc_label}")
    stamp_neoforge_toml(client_stage, f"{args.version}+mc{args.mc_label}")
    client_jar = out_dir / f"atom-{args.version}+mc{args.mc_label}.jar"
    package_jar(client_stage, client_jar)

    with zipfile.ZipFile(client_jar, "r") as zf:
        names = set(zf.namelist())
        for req in (
            "fabric.mod.json",
            "META-INF/neoforge.mods.toml",
            "dev/atom/voice/fabric/AtomFabricMod.class",
            "dev/atom/voice/neoforge/AtomNeoForgeMod.class",
        ):
            if req not in names:
                raise RuntimeError(f"Unified client JAR missing entry: {req}")
    print(f"[ok] {client_jar.name} ({client_jar.stat().st_size:,} bytes) — unified Fabric + NeoForge!")

    # 3. Compile ALL 4 server adapters into one universal server JAR
    srv_root = repo / "mod" / "server" / "src" / "main" / "java" / "dev" / "atom" / "voice" / "server"
    fabric_srv_src = list(srv_root.glob("*.java")) + list((srv_root / "fabric").glob("*.java"))
    paper_srv_src = list((srv_root / "paper").glob("*.java"))
    velocity_srv_src = list((srv_root / "velocity").glob("*.java"))
    neoforge_srv_src = list((srv_root / "neoforge").glob("*.java"))

    print(f"[javac] mod/server Fabric ({len(fabric_srv_src)} files)...")
    run_javac("server-fabric", fabric_srv_src, server_classes, [common_classes, mc_jar, *lib_jars, loader_jar, *fapi_jars], work_dir)

    print(f"[javac] mod/server Paper/Purpur ({len(paper_srv_src)} files)...")
    run_javac("server-paper", paper_srv_src, server_classes, [common_classes, *srv_apis["paper"], *lib_jars], work_dir)

    print(f"[javac] mod/server Velocity ({len(velocity_srv_src)} files)...")
    run_javac("server-velocity", velocity_srv_src, server_classes, [common_classes, *srv_apis["velocity"], *lib_jars], work_dir)

    print(f"[javac] mod/server NeoForge ({len(neoforge_srv_src)} files)...")
    run_javac("server-neoforge", neoforge_srv_src, server_classes, [common_classes, mc_jar, *srv_apis["neoforge"], *lib_jars], work_dir)

    server_stage = work_dir / "stage-server"
    copy_tree(common_classes, server_stage)
    copy_tree(server_classes, server_stage)
    copy_tree(repo / "mod" / "server" / "src" / "main" / "resources", server_stage)
    stamp_server_manifests(server_stage, args.version, f"{args.version}+mc{args.mc_label}")
    server_jar = out_dir / f"atom-{args.version}+mc{args.mc_label}-server.jar"
    package_jar(server_stage, server_jar)

    required_adapters = [
        "dev/atom/voice/server/fabric/AtomFabricServerMod.class",
        "dev/atom/voice/server/neoforge/AtomNeoForgeServerMod.class",
        "dev/atom/voice/server/paper/AtomPaperServerPlugin.class",
        "dev/atom/voice/server/velocity/AtomVelocityServerPlugin.class",
        "fabric.mod.json",
        "META-INF/neoforge.mods.toml",
        "plugin.yml",
        "paper-plugin.yml",
        "velocity-plugin.json",
    ]
    with zipfile.ZipFile(server_jar, "r") as zf:
        names = set(zf.namelist())
        missing = [r for r in required_adapters if r not in names]
        if missing:
            raise RuntimeError(f"Universal server JAR missing entries: {missing}")
    print(f"[ok] {server_jar.name} ({server_jar.stat().st_size:,} bytes) — verified all 4 adapters!")

    shutil.rmtree(work_dir, ignore_errors=True)


if __name__ == "__main__":
    main()
