"""Offline assertions for weekly source compatibility and owner-directed scope."""
from pathlib import Path
import json
import tempfile
import unittest

from prepare_linked_smoke import ROOT, TARGETS, cmake_archive, release_layout


class SmokeLayoutTests(unittest.TestCase):
    def test_old_source_tags_preserve_their_native_rust_target(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            self.assertEqual(release_layout(root, 'windows-arm64', 'aarch64-pc-windows-msvc'),
                             {'linked': False, 'rust_target': 'aarch64-pc-windows-msvc'})
            path = root / 'crates/avid-media-bridge/build.rs'; path.parent.mkdir(parents=True); path.touch()
            self.assertEqual(release_layout(root, 'windows-arm64', 'aarch64-pc-windows-msvc'),
                             {'linked': True, 'rust_target': 'aarch64-pc-windows-gnullvm'})
            self.assertEqual(release_layout(root, 'linux-arm64', 'aarch64-unknown-linux-gnu')['rust_target'], 'aarch64-unknown-linux-gnu')

    def test_cmake_downloads_are_pinned_by_controller_for_both_generations(self):
        with tempfile.TemporaryDirectory() as temp:
            source = Path(temp)
            marker = source / 'runtime/linked/cmake.json'
            marker.parent.mkdir(parents=True)
            current = json.loads((ROOT / 'runtime/linked/cmake.json').read_text())
            for target_id, _ in TARGETS.values():
                self.assertIn('/v3.31.6/', cmake_archive(source, target_id)['url'])
            marker.write_text('{"archives": {"linux-arm64": {"url": "https://example.invalid"}}}')
            for target_id, _ in TARGETS.values():
                item = cmake_archive(source, target_id)
                suffix = target_id.replace('linux-arm64', 'linux-aarch64')
                extension = '.zip' if suffix.startswith('windows-') else '.tar.gz'
                version = current['version']
                self.assertEqual(item['url'], f'https://github.com/Kitware/CMake/releases/download/v{version}/cmake-{version}-{suffix}{extension}')
                self.assertRegex(item['sha256'], r'^[a-f0-9]{64}$')

    def test_schedule_targets_and_diagnostic_scope_remain_fixed(self):
        workflow = (ROOT / '.github/workflows/weekly-release-smoke.yml').read_text()
        self.assertIn("cron: '17 16 * * 0'", workflow)
        self.assertNotIn('workflow_dispatch:', workflow)
        self.assertNotIn('pull_request:', workflow)
        self.assertNotIn('push:', workflow)
        self.assertNotIn('macos-', workflow)
        self.assertNotIn('upload-artifact', workflow)
        self.assertNotIn('--all-targets', workflow)
        self.assertNotIn('--all-features', workflow)
        self.assertIn("if: github.run_attempt == 1", workflow)
        self.assertIn('--test compatibility --test linked_smoke', workflow)
        self.assertIn('AVID_FFMPEG_PREFIX=', workflow)
        self.assertEqual(set(TARGETS), {'linux-x64', 'linux-arm64', 'windows-x64', 'windows-arm64'})
        for target in ('macos-arm64', 'android-arm64', 'ios-arm64'):
            with self.assertRaises(ValueError): release_layout(ROOT, target, 'unused')


if __name__ == '__main__':
    unittest.main()
