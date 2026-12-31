"""Tests for .claude/settings.json: the push commands that it denies to an agent, and the one plugin that it turns on."""

import json
import unittest
from fnmatch import fnmatchcase
from pathlib import Path

SETTINGS = json.loads(Path(__file__).resolve().parents[2].joinpath(".claude/settings.json").read_text(encoding="utf-8"))


def denied(command):
    """Say whether a deny rule matches the command."""
    return any(fnmatchcase(f"Bash({command})", rule) for rule in SETTINGS["permissions"]["deny"])


class AgentSettingsTest(unittest.TestCase):
    def test_a_push_to_main_is_denied(self):
        for command in (
            "git push origin main",
            "git push -u origin main",
            "git push origin main --force",
            "git push --force origin +main",
            "git push origin HEAD:main",
            "git push origin feature:refs/heads/main",
            "git push origin refs/heads/main",
            "git -C . push origin main",
            "git -C . push origin HEAD:main",
            "git push --all origin",
            "git push --mirror origin",
        ):
            with self.subTest(command):
                self.assertTrue(denied(command))

    def test_other_work_is_not_denied(self):
        for command in (
            "git push origin fix/domain",
            "git push -u origin docs/main-notes",
            "git push origin harness/hooks-and-settings",
            "git push origin maintenance",
            "git push origin domain:domain",
            "git -C . push origin fix/domain",
            'git commit -s -m "Deny a push to main in settings"',
        ):
            with self.subTest(command):
                self.assertFalse(denied(command))

    def test_keel_is_the_only_plugin_and_comes_from_one_commit(self):
        self.assertEqual(SETTINGS["enabledPlugins"], {"keel@keel": True})
        self.assertEqual(list(SETTINGS["extraKnownMarketplaces"]), ["keel"])
        self.assertEqual(list(SETTINGS["extraKnownMarketplaces"]["keel"]), ["source"])
        source = SETTINGS["extraKnownMarketplaces"]["keel"]["source"]
        self.assertEqual(set(source), {"source", "repo", "ref"})
        self.assertEqual((source["source"], source["repo"]), ("github", "quiet-node/keel"))
        self.assertRegex(source["ref"], r"\A[0-9a-f]{40}\Z")

    def test_the_settings_hold_nothing_else(self):
        """A setting that lets an agent do more, such as an allow rule, needs a change of this test."""
        self.assertEqual(set(SETTINGS), {"$schema", "extraKnownMarketplaces", "enabledPlugins", "permissions"})
        self.assertEqual(list(SETTINGS["permissions"]), ["deny"])


if __name__ == "__main__":
    unittest.main()
