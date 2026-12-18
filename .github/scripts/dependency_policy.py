"""Read-only eligibility check for the trusted workflow_run job (Python 3.11+)."""
import base64
import json
import os
from pathlib import Path
import re
import subprocess
import tomllib

BOT = "dependabot[bot]"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
REQUIRED = {
    "fmt", "clippy", "dependency policy", "gitleaks (secret scan)",
    "cargo-deny (advisories, licenses, bans)", "codeql (Rust)",
    "test (ubuntu-latest)", "test (windows-latest)",
    "build (ubuntu-latest)", "build (windows-latest)",
}


def compatible(old, new):
    # Rust's default caret semantics. Exclude prereleases and build metadata.
    if not all(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", v) for v in (old, new)):
        return False
    a, b = (tuple(map(int, v.split("."))) for v in (old, new))
    return a < b and a[0] == b[0] and (a[0] > 0 or a[1] == b[1] > 0)


def packages(lock):
    entries = {}
    for package in lock["package"]:
        key = (package["name"], package.get("source"))
        entries.setdefault(key, {})[package["version"]] = package.get("checksum")
    return entries


def compatible_lockfiles(before, after):
    old, new = packages(before), packages(after)
    if old.keys() != new.keys() or before["version"] != after["version"]:
        return False
    changed = False
    for key, versions in old.items():
        updated = new[key]
        if versions == updated:
            continue
        if key[1] != REGISTRY or any(versions[v] != updated[v] for v in versions.keys() & updated.keys()):
            return False
        removed = versions.keys() - updated.keys()
        added = updated.keys() - versions.keys()
        if len(removed) != 1 or len(added) != 1 or not compatible(removed.pop(), added.pop()):
            return False
        changed = True
    return changed


def security_commit(commit, base, head):
    # Trust signed bot metadata only. The PR title, labels and body are editable.
    detail = commit["commit"]
    files = commit["files"]
    return (
        commit["sha"] == head and commit["author"]["login"] == BOT
        and detail["verification"]["verified"] is True
        and [p["sha"] for p in commit["parents"]] == [base]
        and len(files) == 1 and files[0]["filename"] == "Cargo.lock"
        and files[0]["status"] == "modified"
        and re.search(r"(?m)^[ \t]*dependency-group: cargo-security$", detail["message"]) is not None
    )


def eligible(run, repo, base, get):
    if (run["event"] != "pull_request" or run["conclusion"] != "success"
            or run["path"] != ".github/workflows/ci.yml" or run["actor"]["login"] != BOT
            or run["head_repository"]["full_name"] != repo or len(run["pull_requests"]) != 1):
        return False
    ref = run["pull_requests"][0]
    head = run["head_sha"]
    if ref["head"]["sha"] != head or ref["base"]["sha"] != base:
        return False
    path = f'pulls/{int(ref["number"])}'
    pr = get(path)
    if (pr["user"]["login"] != BOT or pr["state"] != "open" or pr["draft"]
            or pr["head"]["repo"]["full_name"] != repo or pr["base"]["repo"]["full_name"] != repo
            or pr["head"]["sha"] != head or pr["base"]["sha"] != base or pr["base"]["ref"] != "main"
            or not pr["head"]["ref"].startswith("dependabot/cargo/")
            or pr["commits"] != 1 or pr["changed_files"] != 1
            or pr["requested_reviewers"] or pr["requested_teams"] or get(path + "/reviews")
            or pr["mergeable_state"] != "clean" or pr["mergeable"] is not True):
        return False
    if not security_commit(get(f"commits/{head}"), base, head):
        return False
    result = get(f'actions/runs/{run["id"]}/attempts/{run["run_attempt"]}/jobs?per_page=100')
    jobs = result["jobs"]
    if (len(jobs) != result["total_count"] or not REQUIRED <= {j["name"] for j in jobs}
            or any(j["conclusion"] != "success" or j["head_sha"] != head for j in jobs)):
        return False

    def lock(sha):
        data = get(f"contents/Cargo.lock?ref={sha}")
        return tomllib.loads(base64.b64decode(data["content"]).decode("utf-8"))

    return compatible_lockfiles(lock(base), lock(head))


if __name__ == "__main__":
    repository = os.environ["GITHUB_REPOSITORY"]
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())["workflow_run"]

    def fetch(path):
        return json.loads(subprocess.check_output(["gh", "api", f"repos/{repository}/{path}"]))

    if eligible(event, repository, os.environ["GITHUB_SHA"], fetch):
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            print("eligible=true", file=output)
    else:
        print("Human review required. No merge requested.")
