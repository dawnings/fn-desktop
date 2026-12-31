"""Report path evidence from JSON without recording names, URLs or secrets."""
import json
import re
import sys
from collections import Counter
from pathlib import PurePosixPath

MEDIA = {".mkv", ".mp4", ".iso", ".m4v", ".mov", ".ts", ".avi", ".webm", ".m2ts"}
ART = {".jpg", ".png", ".jpeg", ".webp", ".avif"}
SUBS = {".srt", ".ass", ".ssa", ".vtt", ".sub", ".sup"}


def classify(value, field):
    if not value:
        return "empty"
    path = value.split("?", 1)[0].split("#", 1)[0]
    suffix = PurePosixPath(path).suffix.lower()
    if suffix in ART or re.search("poster|backdrop|artwork|thumb|still_path", field, re.I):
        return "artwork"
    if suffix in SUBS or "subtitle" in field.lower():
        return "subtitle"
    if suffix == ".strm":
        return "stream pointer"
    if "://" in value or value.startswith("//"):
        return "URL or network reference"
    if any(char in value for char in ("\x00", "\r", "\n", "|")) or ".." in path.split("/"):
        return "invalid path"
    if value.startswith("/"):
        if suffix in MEDIA and path == value:
            return "absolute media candidate; verify permissions and mount"
        return "absolute-looking; not confirmed media"
    return "relative or display path" if "/" in value else "name or label"


def inspect(obj, key="data", depth=0):
    if depth > 32:
        return
    if isinstance(obj, list):
        for element in obj:
            yield from inspect(element, key+"[]", depth+1)
    elif isinstance(obj, dict):
        for name, value in obj.items():
            if not re.fullmatch("[A-Za-z_]{1,40}", name):
                continue
            if re.search("token|cookie|auth|secret|pass|sign|key|header", name, re.I):
                continue
            field = key+"."+name
            if isinstance(value, str) and re.search("path|file|location|dir$|url|poster|backdrop", name, re.I):
                yield field, classify(value, field)
            else:
                yield from inspect(value, field, depth+1)


def report(obj):
    if not isinstance(obj, dict):
        raise ValueError("Expected JSON object")
    code = obj.get("code")
    print("code", code if type(code) is int else "unknown")
    if code != 0 or type(code) is not int or obj.get("data") is None:
        print("No successful data response; path availability unknown")
        return
    matches = Counter(inspect(obj["data"]))
    if not matches:
        print("No recognizable path fields in response")
    for (key, kind), count in sorted(matches.items()):
        print(key, kind, count)


if __name__ == "__main__":
    try:
        report(json.load(sys.stdin))
    except (ValueError, RecursionError):
        sys.exit("Expected a JSON response object")
