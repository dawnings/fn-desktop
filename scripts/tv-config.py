"""Export only the two interoperability parameters from a local sign.py."""
import ast
import json
import os
import pathlib
import re
import sys

src = pathlib.Path(sys.argv[1]).read_text()
fn = next(n for n in ast.parse(src).body if isinstance(n, ast.FunctionDef) and n.name == 'generate_signature_py')
defaults = dict(zip([a.arg for a in fn.args.args][-len(fn.args.defaults):], fn.args.defaults))
extra = next(ast.literal_eval(re.search(r"""extra_i\s*=\s*(['"][^'"]+['"])""", line)[1])
             for line in src.splitlines() if '影视' in line and 'extra_i' in line)
os.umask(0o077)
with open(sys.argv[2], 'x') as out:
    json.dump(dict(prefix=ast.literal_eval(defaults['prefix']), extra=extra), out)
