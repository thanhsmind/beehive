import pathlib
import tempfile

import ledger

store = pathlib.Path(tempfile.mkdtemp())
ledger.add_result(store, "t")
assert ledger.count_results(store, "t") == 1
assert ledger.count_results(store, "other") == 0
print("2 checks passed")
