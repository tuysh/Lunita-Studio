"""Exercise the release decision without credentials, tags or writes to GitHub."""
import unittest

from release_candidate import CHECKS, PACKAGES, candidate, validate_tag

SHA = "1" * 40


class CandidateTests(unittest.TestCase):
    def setUp(self):
        def run(workflow, key):
            return {
                "id": key, "path": ".github/workflows/" + workflow, "event": "push",
                "head_sha": SHA, "head_branch": "main", "conclusion": "success",
                "head_repository": {"id": 123}, "repository": {"id": 123},
                "html_url": "https://example.com/run",
            }

        self.checks = run("checks.yml", 1)
        self.packages = run("release.yml", 2)
        self.artifact = {
            "id": 90, "name": "lunita-linux-x86_64", "expired": False,
            "digest": "sha256:" + "a" * 64,
            "workflow_run": {"id": 2, "head_sha": SHA, "head_branch": "main",
                             "repository_id": 123, "head_repository_id": 123},
        }
        self.answers = {
            "workflows/checks.yml/runs": {"workflow_runs": [self.checks]},
            "workflows/release.yml/runs": {"workflow_runs": [self.packages]},
            "runs/1/jobs": {"jobs": [{"name": n, "conclusion": "success"} for n in CHECKS]},
            "runs/2/jobs": {"jobs": [{"name": n, "conclusion": "success"} for n in PACKAGES]},
            "runs/2/artifacts": {"total_count": 1, "artifacts": [self.artifact]},
        }

    def api(self, url):
        path, _, query = url.partition("?")
        if path.startswith("workflows/"):
            self.assertIn(f"event=push&branch=main&head_sha={SHA}", query)
        return self.answers[path]

    def test_exact_commit(self):
        self.assertEqual(candidate(self.api, SHA),
                         {"commit": SHA, "checked": "true", "run": 2, "artifact": 90})

    def test_only_rerun_missing_checks(self):
        self.answers["workflows/checks.yml/runs"]["workflow_runs"].clear()
        self.assertEqual(candidate(self.api, SHA),
                         {"commit": SHA, "checked": "false", "run": 2, "artifact": 90})

    def test_no_main_push(self):
        self.checks["conclusion"] = "cancelled"
        self.answers["workflows/release.yml/runs"]["workflow_runs"].clear()
        self.assertEqual(candidate(self.api, SHA), {"commit": SHA, "checked": "false"})

    def test_expired_missing_or_ambiguous_artifact(self):
        for count in (0, 2, 1):
            self.answers["runs/2/artifacts"]["total_count"] = count
            self.artifact["expired"] = count == 1
            self.assertEqual(candidate(self.api, SHA), {"commit": SHA, "checked": "true"})

    def test_incomplete_smoke_matrix_or_pending_run(self):
        self.answers["runs/2/jobs"]["jobs"].pop()
        self.assertNotIn("artifact", candidate(self.api, SHA))
        self.packages["conclusion"] = None
        self.assertNotIn("artifact", candidate(self.api, SHA))

    def test_failed_main_run_blocks_publication(self):
        for run in (self.checks, self.packages):
            run["conclusion"] = "failure"
            with self.assertRaises(ValueError):
                candidate(self.api, SHA)
            run["conclusion"] = "success"

    def test_wrong_commit_branch_workflow_or_fork(self):
        for key, value in (("head_sha", "2" * 40), ("head_branch", "feature"),
                           ("event", "pull_request"), ("head_repository", {"id": 999}),
                           ("path", ".github/workflows/unrelated.yml")):
            original = self.packages[key]
            self.packages[key] = value
            with self.assertRaises(ValueError):
                candidate(self.api, SHA)
            self.packages[key] = original

    def test_artifact_must_belong_to_approved_run(self):
        self.artifact["workflow_run"]["id"] = 3
        with self.assertRaises(ValueError):
            candidate(self.api, SHA)

    def test_missing_digest(self):
        del self.artifact["digest"]
        with self.assertRaises(ValueError):
            candidate(self.api, SHA)

    def test_release_tag_matches_workspace(self):
        validate_tag("v1.3.2", "1.3.2")
        for tag in ("v1.3.1", "v1.3.2-rc1", "v1x3x2", "1.3.2"):
            with self.assertRaises(ValueError):
                validate_tag(tag, "1.3.2")


if __name__ == "__main__":
    unittest.main()
