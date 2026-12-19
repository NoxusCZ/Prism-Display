from pathlib import Path
import platform
import sys
from ds_store import DSStore

root = Path(sys.argv[1])
assert (root / "Applications").readlink() == Path("/Applications")
assert (root / "PrismDisplay.app").is_dir()
with DSStore.open(str(root / ".DS_Store"), "r") as db:
    for name, pos in [("PrismDisplay.app", (153, 167)), ("Applications", (507, 167))]:
        actual = db[name]["Iloc"]
        assert tuple(actual) == pos, (name, actual)
    options = db["."]["icvp"]
    assert options["iconSize"] == 128
    assert options["backgroundImageAlias"]
    print("Verified icon locations, Applications link, 128-point icons and background on", platform.machine())
