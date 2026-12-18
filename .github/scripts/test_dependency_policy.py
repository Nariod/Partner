"""Offline regression tests. No network, GitHub credentials or live merges."""
import base64
import copy
import unittest

from dependency_policy import BOT, REGISTRY, REQUIRED, compatible, compatible_lockfiles, eligible


def lock(version):
    data = f'''version = 4
[[package]]
name = "example"
source = "{REGISTRY}"
version = "{version}"
checksum = "fixture-{version}"
'''
    return {"content": base64.b64encode(data.encode()).decode()}


class PolicyTests(unittest.TestCase):
    def setUp(self):
        self.repo = "owner/Partner"
        self.run = {
            "id": 8, "run_attempt": 2, "actor": {"login": BOT},
            "path": ".github/workflows/ci.yml", "head_sha": "head",
            "head_repository": {"full_name": self.repo},
            "conclusion": "success", "event": "pull_request",
            "pull_requests": [{"number": 7, "head": {"sha": "head"}, "base": {"sha": "base"}}],
        }
        self.pr = {
            "user": {"login": BOT}, "state": "open", "draft": False,
            "base": {"sha": "base", "repo": {"full_name": self.repo}, "ref": "main"},
            "head": {"sha": "head", "repo": {"full_name": self.repo}, "ref": "dependabot/cargo/cargo-security-update"},
            "commits": 1, "changed_files": 1, "mergeable": True, "mergeable_state": "clean",
            "requested_reviewers": [], "requested_teams": [],
        }
        self.commit = {
            "sha": "head", "parents": [{"sha": "base"}], "author": {"login": BOT},
            "files": [{"filename": "Cargo.lock", "status": "modified"}],
            "commit": {"message": "Bump example\n---\n  dependency-group: cargo-security\n...",
                       "verification": {"verified": True}},
        }
        self.jobs = [{"name": n, "head_sha": "head", "conclusion": "success"} for n in REQUIRED]
        self.data = {
            "pulls/7": self.pr, "pulls/7/reviews": [], "commits/head": self.commit,
            "actions/runs/8/attempts/2/jobs?per_page=100": {"jobs": self.jobs, "total_count": len(self.jobs)},
            "contents/Cargo.lock?ref=base": lock("1.2.3"),
            "contents/Cargo.lock?ref=head": lock("1.3.0"),
        }

    def allowed(self):
        return eligible(self.run, self.repo, "base", self.data.__getitem__)

    def reject_changes(self, target, **mutations):
        for key, value in mutations.items():
            with self.subTest(key=key):
                previous = target[key]
                target[key] = value
                self.assertFalse(self.allowed())
                target[key] = previous

    def test_signed_security_update(self):
        self.assertTrue(self.allowed())

    def test_run_must_match(self):
        self.reject_changes(self.run, event="push", conclusion="failure", path="other.yml",
                            actor={"login": "person"}, pull_requests=[], head_sha="another",
                            head_repository={"full_name": "fork/Partner"})

    def test_human_review_takes_priority(self):
        self.reject_changes(self.pr, draft=True, state="closed", mergeable_state="blocked",
                            requested_reviewers=[{}], requested_teams=[{}], user={"login": "person"})
        self.data["pulls/7/reviews"].append({"state": "CHANGES_REQUESTED"})
        self.assertFalse(self.allowed())

    def test_no_forks_or_stale_revisions(self):
        self.reject_changes(self.pr["head"], sha="new", ref="dependabot/github_actions/foo",
                            repo={"full_name": "fork/Partner"})
        self.reject_changes(self.pr["base"], sha="newer", ref="dev")
        self.reject_changes(self.commit, parents=[{"sha": "other"}], sha="other")

    def test_signed_group_and_lock_only(self):
        self.reject_changes(self.commit["commit"], message="ordinary bump", verification={"verified": False})
        self.reject_changes(self.pr, commits=2, changed_files=2)
        self.reject_changes(self.commit, author={"login": "someone"})
        self.reject_changes(self.commit["files"][0], filename="Cargo.toml", status="renamed")

    def test_every_check_is_required(self):
        for result in ("skipped", "failure", "cancelled", None):
            self.reject_changes(self.jobs[0], conclusion=result)
        self.reject_changes(self.jobs[0], name="unexpected", head_sha="other")
        self.jobs.pop()
        self.assertFalse(self.allowed())

    def test_cargo_caret_semantics(self):
        for old, new in [("1.0.0", "1.1.0"), ("0.4.4", "0.4.5"), ("2.0.0", "2.0.1")]:
            self.assertTrue(compatible(old, new))
        for old, new in [("1.0.0", "2.0.0"), ("0.4.0", "0.5.0"), ("0.0.1", "0.0.2"),
                         ("1.1.1", "1.1.0"), ("1.1.1", "1.1.1"), ("1.1.1", "1.1.2-rc.1")]:
            self.assertFalse(compatible(old, new))
        self.data["contents/Cargo.lock?ref=head"] = lock("2.0.0")
        self.assertFalse(self.allowed())

    def test_review_new_dependencies_sources_and_checksum_changes(self):
        entry = {"name": "crate", "version": "1.0.0", "source": REGISTRY, "checksum": "foo"}
        old = {"version": 4, "package": [entry, dict(entry, name="second")]}
        after = copy.deepcopy(old)
        after["package"][0]["version"] = "1.0.1"
        self.assertTrue(compatible_lockfiles(old, after))
        for change in ({"source": "git+example"}, {"checksum": "bar"}, {"version": "2.0.0"}):
            trial = copy.deepcopy(after)
            trial["package"][1].update(change)
            self.assertFalse(compatible_lockfiles(old, trial))
        after["package"].append(dict(entry, name="new"))
        self.assertFalse(compatible_lockfiles(old, after))
