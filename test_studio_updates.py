"""Offline release selection and fail-closed update tests."""

import json
import tempfile
import unittest
from unittest.mock import patch

import studio_updates as updates


def release(v):
    name = updates.filename(v)
    return {"tag_name": "v" + v, "assets": [
        {"name": name, "size": 5000, "state": "uploaded"},
        {"name": name + ".sig", "size": 384, "state": "uploaded"},
    ]}


class UpdateTest(unittest.TestCase):
    def test_fast_expiry_vietnam_midnight(self):
        import app

        saved = {"fast": True, "models": {"codex": "one"}}
        for instant, expected in [(1798736399, True), (1798736400, False), (1798736401, False)]:
            with patch.object(app.time, "time", return_value=instant):
                self.assertEqual(app.preferences(saved).get("fast", False), expected)

    def test_skip_private_editions(self):
        item = release("2.0.0")
        item["tag_name"] = "base-v2.0.0"
        self.assertFalse(updates.newest([item]))

    def test_prefetch_cache_and_reverification(self):
        def fetch(url, target, limit):
            target.write_bytes(b"test")

        with tempfile.TemporaryDirectory() as temp, patch.dict("os.environ", LOCALAPPDATA=temp), \
                patch.object(updates, "check", return_value="2.0.0"), \
                patch.object(updates, "github", side_effect=fetch) as network, \
                patch.object(updates, "verify") as verify, patch.object(updates.subprocess, "Popen") as launch:
            self.assertEqual(updates.prefetch(), "2.0.0")
            self.assertEqual(network.call_count, 2)
            self.assertEqual(verify.call_count, 1)
            updates.download("2.0.0")
            self.assertEqual(network.call_count, 2)
            self.assertEqual(verify.call_count, 2)
            verify.side_effect = updates.UpdateError("invalid")
            with self.assertRaises(updates.UpdateError):
                updates.prefetch()
            self.assertEqual(network.call_count, 4)
            launch.assert_not_called()

    def test_no_release_or_older(self):
        self.assertEqual(updates.newest([]), "")
        self.assertEqual(updates.newest([release(updates.VERSION), release("1.0.0")]), "")

    def test_stable_numeric_order(self):
        items = [release("1.2.0"), release("1.10.0"), dict(release("2.0.0"), prerelease=True),
                 dict(release("3.0.0"), draft=True), {"tag_name": "v../bad"}]
        with patch.object(updates, "github", return_value=json.dumps(items)) as call:
            self.assertEqual(updates.check(), "1.10.0")
            call.assert_called_once_with(f"https://api.github.com/repos/{updates.REPO}/releases?per_page=100")

    def test_missing_or_invalid_signature(self):
        for size in [0, 1, 383, 385]:
            item = release("1.2.0")
            item["assets"][1]["size"] = size
            with self.assertRaises(updates.UpdateError):
                updates.newest([item])
        item["assets"].pop()
        with self.assertRaises(updates.UpdateError):
            updates.newest([item])

    def test_reject_unexpected_version(self):
        with patch.object(updates, "check", return_value="1.4.0"), patch.object(updates, "github") as run:
            for v in ["../test", "1.0.0", "1.3.0", "v1.2.0", "1.2.0-beta", None]:
                with self.assertRaises(updates.UpdateError):
                    updates.download(v)
            run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
