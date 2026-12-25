#!/usr/bin/env python3
"""Write THIRD-PARTY-NOTICES.md from desktop/Cargo.lock. Run it after a dependency changes; needs cargo."""
import glob
import json
import os
import re
import subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked",
                                           "--manifest-path", os.path.join(ROOT, "desktop", "Cargo.toml")]))
out = ["# Other people's work in the desktop program\n",
       "Everything `desktop/Cargo.lock` names, on any of the systems. Some are only used while building.\n"]
for k in sorted(meta["packages"], key=lambda k: k["name"]):
    if not k["source"]:
        continue
    files = [f for f in sorted(glob.glob(os.path.dirname(k["manifest_path"]) + "/**/*", recursive=True))
             if re.match(r"(LICEN[SC]E|COPYING|NOTICE|UNLICENSE)", os.path.basename(f), re.I) and os.path.isfile(f)]
    out.append("## {} {}\n\nLicense: {}. {}\n".format(k["name"], k["version"], k["license"], k["repository"] or ""))
    if not files:
        # Its package has no text of its own. All of these offer MIT, so its terms are printed here.
        assert "MIT" in k["license"], k["name"]
        with open(os.path.join(ROOT, "LICENSE")) as h:
            terms = h.read().replace("Copyright (c) 2026 Phylax LLC", "Copyright (c) the authors of " + k["name"])
        out.append("```\n" + terms.strip() + "\n```\n")
    for f in files:
        with open(f, errors="replace") as h:
            out.append("```\n" + h.read().strip() + "\n```\n")
with open(os.path.join(ROOT, "THIRD-PARTY-NOTICES.md"), "w") as h:
    h.write("\n".join(out))
