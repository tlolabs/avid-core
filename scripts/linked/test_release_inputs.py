"""Check that linked packages describe the locked codecs and Apple resources."""
import hashlib
import json
import plistlib
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class ReleaseInputsTests(unittest.TestCase):
    def test_native_image_licenses_match_lock(self):
        packages = tomllib.loads((ROOT / 'Cargo.lock').read_text())['package']
        locked = {f"{item['name']}-{item['version']}" for item in packages}
        spec = json.loads((ROOT / 'runtime/linked/spec.json').read_text())
        for name, dep in spec['native_image_dependencies'].items():
            self.assertIn(f"{name}-{dep['version']}", locked)
        directory = ROOT / 'licenses/image-optimization'
        notices = json.loads((directory / 'sources.json').read_text())
        for item in notices['license_files']:
            with self.subTest(path=item['file']):
                if 'package' in item:
                    self.assertIn(item['package'], locked)
                data = (directory / item['file']).read_bytes()
                self.assertEqual(hashlib.sha256(data).hexdigest(), item['sha256'])

    def test_apple_library_manifests_cover_local_and_user_selected_files(self):
        for directory in ('AVIDCore', 'AVIDTranscription/Sources/AVIDTranscription/Resources'):
            with self.subTest(directory=directory):
                path = ROOT / 'apple' / directory / 'PrivacyInfo.xcprivacy'
                manifest = plistlib.loads(path.read_bytes())
                self.assertIs(manifest['NSPrivacyTracking'], False)
                self.assertEqual(manifest['NSPrivacyCollectedDataTypes'], [])
                access = {item['NSPrivacyAccessedAPIType']: item['NSPrivacyAccessedAPITypeReasons']
                          for item in manifest['NSPrivacyAccessedAPITypes']}
                self.assertCountEqual(access['NSPrivacyAccessedAPICategoryFileTimestamp'],
                                      ['C617.1', '3B52.1'])
