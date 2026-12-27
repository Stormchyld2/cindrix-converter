#!/usr/bin/env bash
# Runs native UI scenarios of the real app (WebKitGTK) under Xvfb. Usage: scripts/linux-selftest.sh <scenario> [extra json fields]
# Needs: npm run build done, cargo build of cindrix-converter and cindrix-cli, Ghostscript at $CINDRIX_GS_ROOT.
set -euo pipefail
sc=${1:-main}; extra=${2:-}
root=$(cd "$(dirname "$0")/.." && pwd)
w=/tmp/lst-$sc; rm -rf "$w"; mkdir -p "$w/data" "$w/out"
"$root/target/debug/cindrix-cli" fixtures "$w/fx" 60 >/dev/null
icc=${CINDRIX_GS_ROOT:-/opt/gsroot}/iccprofiles/default_cmyk.icc
spec=$(python3 - "$sc" "$w" "$icc" "$extra" <<'PY'
import json,sys
sc,w,icc,extra=sys.argv[1:5]
fx=w+"/fx"
d={"scenario":sc,"result":w+"/result.json","inputs":[fx+"/geometry_alternating.pdf",fx+"/geometry_mixed.pdf",fx+"/images.pdf"],"outDir":w+"/out","icc":icc,"hold":2000,
   "fileAsDir":w+"/afile.txt","badDir":"/proc/nope/x","book":fx+"/book_60.pdf","expectReject":["geometry_mixed.pdf","images.pdf"]}
open(w+"/afile.txt","w").write("x")
if extra: d.update(json.loads(extra))
print(json.dumps(d))
PY
)
CINDRIX_DATA_DIR="$w/data" CINDRIX_SELFTEST="$spec" timeout 300 xvfb-run -a -s "-screen 0 ${SCREEN:-1600x1000x24}" "$root/target/debug/cindrix-converter" >"$w/app.log" 2>&1 || true
python3 - "$w/result.json" <<'PY'
import json,sys
r=json.load(open(sys.argv[1]))
for s in r["steps"]: print(("PASS" if s["ok"] else "FAIL"), s["step"], (s.get("detail") or "")[:150])
print("OK" if r["ok"] else "NOT OK"); print(json.dumps(r.get("extra",{}))[:400])
PY
