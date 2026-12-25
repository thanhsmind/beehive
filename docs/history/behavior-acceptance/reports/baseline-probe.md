# Baseline probe on bee 2.138.0 (54f807260), 2026-12-25

Each line is the real output of the installed binary in a throwaway repository, before any change. The script is reports/baseline-probe.sh.

```
H1 an artifact with no build passes on B
{'event_id': 'e1', 'verification': 'verified', 'reasons': [], 'expected_revision': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'revision': {'kind': 'git', 'sha': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'matches_expected': True}}
H2 a replay of old build B with a new event id hides C
{'event_id': 'e1', 'verification': 'verified', 'reasons': [], 'expected_revision': 'b4177aef33ff732d4cb750abc331c9e427ac9a8b', 'revision': {'kind': 'git', 'sha': 'b4177aef33ff732d4cb750abc331c9e427ac9a8b', 'matches_expected': True}}
{'event_id': 'e2', 'verification': 'rejected', 'reasons': ['test_red'], 'expected_revision': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'revision': {'kind': 'git', 'sha': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'matches_expected': True}}
show:
{'event_id': 'e2', 'verification': 'rejected', 'reasons': ['test_red'], 'expected_revision': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'revision': {'kind': 'git', 'sha': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'matches_expected': True}}
C=b4177aef33ff732d4cb750abc331c9e427ac9a8b B=e9865a08e960460b7f44a1b9268860a2235a500f
H3 criteria are relocked with no reason
{'expected_revision': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'revision': 1, 'unchanged': False}
{'expected_revision': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'revision': 2, 'unchanged': False}
H4 a green command that ran zero cases passes
{'event_id': 'e1', 'verification': 'verified', 'reasons': [], 'expected_revision': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'revision': {'kind': 'git', 'sha': 'e9865a08e960460b7f44a1b9268860a2235a500f', 'matches_expected': True}}
```
