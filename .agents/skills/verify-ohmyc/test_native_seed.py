"""Check the native reader fixture without launching a desktop or a provider."""
from contextlib import closing
from pathlib import Path
import sqlite3
import tempfile
import unittest

from native import seed


class NativeSeedTest(unittest.TestCase):
    def test_seeds_an_empty_timeline_and_an_independent_t3_store(self):
        with tempfile.TemporaryDirectory() as root:
            home = Path(root)
            sync = seed(home)
            self.assertGreater(sync, 0)
            with closing(sqlite3.connect(home / 'store/timeline.db')) as db:
                self.assertEqual(db.execute('SELECT count(*) FROM sessions').fetchone(), (0,))
                markers = dict(db.execute('SELECT key, value FROM meta'))
                self.assertEqual(markers['last_sync_at'], str(sync))
                self.assertEqual(markers['last_full_backfill_at'], str(sync))
            with closing(sqlite3.connect(home / 't3/userdata/statev2.sqlite')) as db:
                runs = db.execute('SELECT status FROM orchestration_v2_projection_runs').fetchall()
                self.assertEqual(runs, [('running',)])
            self.assertEqual(set(home.iterdir()), {home / 'store', home / 't3'})


if __name__ == '__main__':
    unittest.main()
