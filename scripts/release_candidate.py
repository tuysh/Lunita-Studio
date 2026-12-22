"""Reuse only successful main pushes for the exact commit being published."""
import json
import os
from pathlib import Path
import re
import subprocess

CHECKS = {"Formato, Clippy y pruebas"}
PACKAGES = {
    "Compilar y comparar Flatpak y AppImage",
    "Abrir los dos paquetes en ubuntu-22.04",
    "Abrir los dos paquetes en ubuntu-24.04",
}


def approved_run(api, workflow, commit, required):
    query = f"workflows/{workflow}/runs?event=push&branch=main&head_sha={commit}&per_page=1"
    runs = api(query)["workflow_runs"]
    if not runs:
        return None
    run = runs[0]
    if (run["path"] != f".github/workflows/{workflow}" or run["event"] != "push"
            or run["head_branch"] != "main" or run["head_sha"] != commit
            or run["head_repository"]["id"] != run["repository"]["id"]):
        raise ValueError(f"Unexpected origin for {workflow}")
    if run["conclusion"] in (None, "cancelled", "skipped"):
        return None
    if run["conclusion"] != "success":
        raise ValueError(f"Check the failed main run before publishing: {run['html_url']}")
    jobs = api(f"runs/{run['id']}/jobs")["jobs"]
    if not required.issubset({j["name"] for j in jobs if j["conclusion"] == "success"}):
        return None
    return run["id"]


def candidate(api, commit):
    checked = approved_run(api, "checks.yml", commit, CHECKS)
    run = approved_run(api, "release.yml", commit, PACKAGES)
    result = {"commit": commit, "checked": "true" if checked else "false"}
    if not run:
        return result
    artifacts = api(f"runs/{run}/artifacts?name=lunita-linux-x86_64")
    if artifacts["total_count"] != 1:
        return result
    artifact = artifacts["artifacts"][0]
    if artifact["expired"]:
        return result
    origin = artifact["workflow_run"]
    if (artifact["name"] != "lunita-linux-x86_64" or origin["id"] != run
            or origin["head_sha"] != commit or origin["head_branch"] != "main"
            or origin["repository_id"] != origin["head_repository_id"]
            or not re.fullmatch(r"sha256:[0-9a-f]{64}", artifact.get("digest") or "")):
        raise ValueError("Untrusted artifact or missing SHA-256 digest")
    return {**result, "run": run, "artifact": artifact["id"]}


def validate_tag(tag, version):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag) or tag != f"v{version}":
        raise ValueError(f"Expected v{version} from Cargo, got {tag!r}")


def main():
    import tomllib  # The tag job runs on Ubuntu 24.04.

    cargo = tomllib.loads(Path("Cargo.toml").read_text())
    validate_tag(os.environ["GITHUB_REF_NAME"], cargo["workspace"]["package"]["version"])
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()

    def api(path):
        url = f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/{path}"
        return json.loads(subprocess.check_output(["gh", "api", url], timeout=30))

    outputs = candidate(api, commit)
    print("Rust checks approved on main:", outputs["checked"])
    print("Package run on main:", outputs.get("run", "fresh build required"))
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
        for name, value in outputs.items():
            print(f"{name}={value}", file=stream)


if __name__ == "__main__":
    main()
