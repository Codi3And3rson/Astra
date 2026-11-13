"""Local logic checks only: no TLS, Pi, or physical acceptance claims."""
import unittest
from pi_https_acceptance_service import State

class StateTests(unittest.TestCase):
    def test_reversible_revision_guard(self):
        s=State();nonce=s.nonce
        self.assertEqual(s.put(dict(run_nonce=nonce,expected_revision=0,value=1))[0],200)
        self.assertEqual(s.snapshot()['revision'],1)
        self.assertEqual(s.put(dict(run_nonce=nonce,expected_revision=0,value=0))[0],409)
        self.assertEqual(s.snapshot()['value'],1)
        self.assertEqual(s.put(dict(run_nonce=nonce,expected_revision=1,value=0))[0],200)
        self.assertEqual(s.snapshot()['revision'],2)
    def test_wrong_session_and_malformed_never_mutate(self):
        s=State();before=s.snapshot()
        for body in [None,{},dict(run_nonce='old',expected_revision=0,value=1),
                     dict(run_nonce=s.nonce,expected_revision=0,value=True),
                     dict(run_nonce=s.nonce,expected_revision=0,value=2)]:
            self.assertIn(s.put(body)[0],(400,409));self.assertEqual(s.snapshot(),before)
    def test_shutdown_reset_and_restart_nonce(self):
        s=State();s.put(dict(run_nonce=s.nonce,expected_revision=0,value=1))
        self.assertEqual(s.reset()['value'],0)
        self.assertEqual(s.reset()['revision'],2)
        self.assertNotEqual(State().nonce,s.nonce)

if __name__=='__main__':unittest.main()
