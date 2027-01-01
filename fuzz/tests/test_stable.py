"""The stable gate replays the seed corpus end to end on the default toolchain."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


class StableGateTest(unittest.TestCase):
    def test_stable_gate_replays_corpus_end_to_end(self):
        with tempfile.TemporaryDirectory() as directory:
            environment = os.environ.copy()
            # Exercise the default stable toolchain independently of cargo-fuzz.
            environment.pop('RUSTUP_TOOLCHAIN', None)
            environment['CARGO_TARGET_DIR'] = str(Path(directory) / 'target')
            result = subprocess.run(
                ['bash', 'fuzz/check-stable.sh'],
                cwd=ROOT, env=environment, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr[-4000:])
            self.assertIn('test result: ok. 1 passed', result.stdout)


if __name__ == '__main__':
    unittest.main()
