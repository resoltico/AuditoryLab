"""Determine whether a change affects the isolated core mutation job."""
import re
import subprocess
import sys
import tomllib

CORE = "auditorylab-core"
DIRECT_INPUTS = (
    "crates/core", ".cargo", "rust-toolchain", "rust-toolchain.toml",
    "docs/formats.md", "docs/recipes.md",
)


def git(*args):
    return subprocess.check_output(["git", *args], text=True)


def locked_core(lock):
    """Include all locked core dependencies, even dormant target and optional edges."""
    by_name = {}
    for package in lock.pop("package"):
        by_name.setdefault(package["name"], []).append(package)

    def resolve(reference):
        name, *qualifiers = reference.split(" ", maxsplit=1)
        candidates = [
            package for package in by_name[name]
            if not qualifiers or qualifiers[0] == package["version"]
            or ("source" in package
                and qualifiers[0] == f"{package['version']} ({package['source']})")
        ]
        if len(candidates) != 1:
            raise ValueError(f"Ambiguous locked dependency {reference}")
        return candidates[0]

    pending = [resolve(CORE)]
    reachable = {}
    while pending:
        package = pending.pop()
        name, version, source = package["name"], package["version"], package.get("source")
        if source is None and name != CORE:
            raise ValueError(f"Cannot prove external path dependency {name} unchanged")
        key = (name, version, source)
        if key not in reachable:
            reachable[key] = package
            pending.extend(resolve(ref) for ref in package.get("dependencies", []))
    return lock, reachable


def manifest_inputs(manifest, package, reachable):
    """Keep global build policy and every workspace specification that can reach core."""
    tables = [package, *package.get("target", {}).values()]
    inherited = {
        name for table in tables
        for kind in ("dependencies", "dev-dependencies", "build-dependencies")
        for name, spec in table.get(kind, {}).items()
        if isinstance(spec, dict) and spec.get("workspace") is True
    }
    names = {name for name, _, _ in reachable} | inherited

    def relevant(entries):
        return {
            name: spec for name, spec in entries.items()
            if name in names or (isinstance(spec, dict) and spec.get("package") in names)
        }

    workspace = manifest["workspace"]
    workspace["dependencies"] = relevant(workspace.get("dependencies", {}))
    if "crates-io" in manifest.get("patch", {}):
        manifest["patch"]["crates-io"] = relevant(manifest["patch"]["crates-io"])
    return manifest


def workflow_inputs(text):
    header, delimiter, jobs = text.partition("\njobs:\n")
    mutation = re.findall(r"^  mutation:\n(.*?)(?=^  \S|\Z)", jobs, re.MULTILINE | re.DOTALL)
    if not delimiter or len(mutation) != 1:
        raise ValueError("Cannot identify the mutation job")
    return header, mutation[0]


def core_changed(base, head):
    git("merge-base", "--is-ancestor", base, head)
    if git("diff", "--name-only", base, head, "--", *DIRECT_INPUTS):
        return True

    def contents(revision, path):
        return git("show", f"{revision}:{path}")

    def workflow(revision):
        return workflow_inputs(contents(revision, ".github/workflows/ci.yml"))

    if workflow(base) != workflow(head):
        return True
    core = tomllib.loads(contents(head, "crates/core/Cargo.toml"))

    def inputs(revision):
        lock, packages = locked_core(tomllib.loads(contents(revision, "Cargo.lock")))
        manifest = tomllib.loads(contents(revision, "Cargo.toml"))
        return lock, packages, manifest_inputs(manifest, core, packages)

    return inputs(base) != inputs(head)


if __name__ == "__main__":
    try:
        changed = core_changed(*sys.argv[1:])
    except (subprocess.CalledProcessError, KeyError, TypeError, ValueError, AttributeError) as error:
        print(f"Core mutation is required because the inputs could not be compared. {error}", file=sys.stderr)
        changed = True
    print(f"core-changed={str(changed).lower()}")
